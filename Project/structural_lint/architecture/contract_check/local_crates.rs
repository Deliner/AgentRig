use super::disallowed::{Policy, Proof};
use crate::structural_lint::architecture::{
    contract_rules::Issue,
    extraction::{BareName, Opening, PathEnd, in_every_build},
    resolution::{
        resolved::{Chosen, Given, Origin, Outside, Reading, Resolved},
        rust::{Asked, Kind, Rust},
    },
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    mem,
    path::{Path, PathBuf},
};

pub(super) struct Crates<'a> {
    pub rust: Vec<Rust<'a>>,
    pub roots: &'a BTreeMap<String, PathBuf>,
    pub disallowed: Policy<'a>,
}

// DECISION: D105
#[derive(Clone, Default)]
struct Judged {
    given: Given,
    banned: BTreeSet<String>,
}

// DECISION: D105
struct Question {
    kinds: &'static [Kind],
    proof: Proof,
    known: HashMap<String, Judged>,
}

impl Question {
    fn new(kinds: &'static [Kind], proof: Proof) -> Self {
        Self {
            kinds,
            proof,
            known: HashMap::new(),
        }
    }
}

struct Entrance<'c, 'a> {
    resolver: &'c Rust<'a>,
    root: &'c Path,
    path: String,
}

#[derive(Default)]
struct Trail {
    entered: Vec<String>,
    left: BTreeMap<String, BTreeSet<String>>,
}

// DECISION: D136
fn led_by_any(led: impl Iterator<Item = Result<Resolved>>) -> Result<Resolved> {
    let (known, astray): (Vec<_>, Vec<_>) = led.partition(Result::is_ok);
    let refused = known.is_empty();
    let known = if refused { astray } else { known };
    let mut combined = Resolved::default();
    for resolved in known {
        combined.extend(resolved?);
    }
    Ok(combined)
}

impl<'a> Crates<'a> {
    // DECISION: D136
    pub fn resolved(
        &self,
        resolver: &Rust<'a>,
        mut asked: Asked,
        end: PathEnd,
    ) -> Result<Resolved> {
        let readings = mem::take(&mut asked.readings);
        let proof = match asked.kinds {
            [_] => Proof::Entered,
            _ => Proof::Named,
        };
        let mut question = Question::new(asked.kinds, proof);
        let given = |opened: &Outside| self.line(opened, &mut question).given;
        let Chosen { taken, guessed } = Chosen::among(readings, given);
        let mut combined = Resolved::default();
        for Reading { path, .. } in &taken {
            combined.extend(self.linked(resolver.read(&asked, path)?, end)?);
        }
        let guessed = guessed.iter().map(|Reading { path, .. }| {
            let mut resolved = resolver.read(&asked, path)?;
            let length = asked.length;
            let named = |external: &String| self.disallowed.names_within(external, length);
            resolved.external.retain(named);
            let files = BTreeSet::new();
            let linked = self.linked(resolved, end)?;
            Ok(Resolved { files, ..linked })
        });
        combined.extend(led_by_any(guessed)?);
        Ok(combined)
    }

    // DECISION: D136
    pub fn linked(&self, resolved: Resolved, end: PathEnd) -> Result<Resolved> {
        let Resolved {
            external, brought, ..
        } = &resolved;
        let mut opened = brought.clone();
        for origin in brought.difference(external) {
            let through = self.entered(origin, end, &mut Trail::default())?;
            opened.extend(through.brought);
        }
        let external = external.clone();
        let own = (!resolved.files.is_empty()).then_some(Ok(resolved));
        let entered = external
            .iter()
            .map(|origin| self.entered(origin, end, &mut Trail::default()));
        let mut combined = led_by_any(own.into_iter().chain(entered))?;
        combined.brought.extend(opened);
        combined.external.extend(external);
        Ok(combined)
    }

    fn entered(&self, origin: &str, end: PathEnd, trail: &mut Trail) -> Result<Resolved> {
        let Some(Entrance {
            resolver,
            root,
            path,
        }) = self.entrance(origin)?
        else {
            return Ok(Resolved::default());
        };
        let origin = origin.trim_start_matches("::").to_owned();
        ensure!(
            !trail.entered.contains(&origin),
            "cyclic local Rust crate reference: {origin}"
        );
        if let Some(brought) = trail.left.get(&origin) {
            let brought = brought.clone();
            return Ok(Resolved {
                brought,
                ..Resolved::default()
            });
        }
        trail.entered.push(origin.clone());
        let mut next = resolver.exported(&path, end)?;
        for external in mem::take(&mut next.external) {
            let inner = self.entered(&external, end, trail)?;
            let opened = next.brought.contains(&external);
            let farther = opened.then_some(inner.brought);
            next.brought.extend(farther.into_iter().flatten());
            next.files.insert(root.to_path_buf());
        }
        trail.entered.pop();
        trail.left.insert(origin, next.brought.clone());
        Ok(next)
    }

    fn entrance(&self, origin: &str) -> Result<Option<Entrance<'_, 'a>>> {
        let origin = origin.trim_start_matches("::");
        let (name, inner) = origin.split_once("::").unwrap_or((origin, ""));
        let Some(root) = self.roots.get(name) else {
            return Ok(None);
        };
        let mut resolvers = self.rust.iter();
        let resolver = resolvers.find(|resolver| resolver.is_root(root));
        let resolver = resolver.with_context(|| {
            format!("local Rust crate root was not analyzed: {}", root.display())
        })?;
        let path = match inner.is_empty() {
            true => "crate".into(),
            false => format!("crate::{inner}"),
        };
        Ok(Some(Entrance {
            resolver,
            root,
            path,
        }))
    }

    // DECISION: D105
    pub fn bans(&self, path: &Path, bare: &BareName) -> Vec<Issue> {
        let bases = self.rust.iter();
        let bases = bases.flat_map(|resolver| resolver.outside_names(path, bare));
        let banned = bases.flat_map(|levels| {
            let kinds = Kind::named_in(bare.namespace);
            self.nearest(&levels, &mut Question::new(kinds, Proof::Named))
        });
        let issues = banned.filter_map(|name| self.disallowed.check(path, bare.line, &name));
        issues.collect()
    }

    // DECISION: D105
    fn nearest(&self, levels: &[Vec<Outside>], question: &mut Question) -> BTreeSet<String> {
        for lines in levels {
            let Judged { given, banned } = self.level(lines, question);
            let found = given.sure() || !banned.is_empty();
            if found {
                return banned;
            }
        }
        BTreeSet::new()
    }

    // DECISION: D105
    fn level(&self, lines: &[Outside], question: &mut Question) -> Judged {
        let mut level = Judged::default();
        let mut sure = Vec::new();
        let mut declared = false;
        for line in lines {
            let Judged { given, banned } = self.line(line, question);
            level.banned.extend(banned);
            level.given = level.given.max(given);
            declared |= given.declared() && line.conditions.is_empty();
            sure.extend(given.sure().then(|| line.conditions.clone()));
        }
        let always = in_every_build(&sure);
        Judged {
            given: match always {
                true => level.given,
                false => level.given.at_times(),
            },
            banned: match declared {
                true => BTreeSet::new(),
                false => level.banned,
            },
        }
    }

    // DECISION: D105
    fn line(&self, line: &Outside, question: &mut Question) -> Judged {
        let mut whole = Judged {
            given: line.given,
            banned: BTreeSet::new(),
        };
        for Origin {
            paths,
            opening,
            conditional,
        } in &line.origins
        {
            let each = paths.iter().map(|path| self.origin(path, question));
            let each = Vec::from_iter(each);
            let given = each.iter().map(|judged| judged.given);
            let given = match opening {
                Opening::Named => given.max().map(Given::by_name),
                Opening::Wildcard => given.min(),
            };
            let given = given.unwrap_or_default();
            whole.given = whole.given.max(match conditional {
                true => given.at_times(),
                false => given,
            });
            whole
                .banned
                .extend(each.into_iter().flat_map(|judged| judged.banned));
        }
        whole
    }

    // DECISION: D105
    fn origin(&self, path: &str, question: &mut Question) -> Judged {
        let proven = self.disallowed.proves(path, question.proof);
        if proven {
            return Judged {
                given: Given::Imported,
                banned: BTreeSet::from([path.to_owned()]),
            };
        }
        if let Some(known) = question.known.get(path) {
            return known.clone();
        }
        let Ok(Some(entrance)) = self.entrance(path) else {
            return Judged {
                given: Given::Guessed,
                banned: BTreeSet::new(),
            };
        };
        question.known.insert(path.to_owned(), Judged::default());
        let opened = entrance.resolver.opens(&entrance.path, question.kinds);
        let judged = self.line(&opened, question);
        question.known.insert(path.to_owned(), judged.clone());
        judged
    }
}
