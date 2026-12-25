use super::catalog::{self, Catalog, Earlier, Entry, Heading, NEXT, Row};
use super::mentions::{Numbers, mentioned};
use super::record;
use super::revision_memory::Snapshot;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::{Repository, Revisions};
use anyhow::{Result, bail, ensure};
use std::{
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
};

struct Checked {
    parents: Vec<String>,
    fork: Option<String>,
}

#[derive(Default)]
struct Issued {
    ids: HashSet<String>,
    next: Option<u32>,
}

impl Issued {
    fn add(&mut self, earlier: Earlier) {
        self.next = self.next.max(Some(earlier.next));
        self.ids
            .extend(earlier.entries.into_iter().map(|entry| entry.id));
    }
}

pub struct Candidate<'a> {
    pub root: &'a Path,
    pub revision: Option<&'a str>,
}

struct Current {
    memory: PathBuf,
    numbers: Numbers,
}

impl Current {
    fn read(context: &Context) -> Result<Self> {
        let memory = fs::relative(&context.root, &context.config.paths.memory)?;
        let numbers = Numbers::read(&memory)?;
        Ok(Self { memory, numbers })
    }

    fn cancels(&self, line: &str) -> bool {
        mentioned(line).any(|id| self.numbers.cancelled(id))
    }
}

// DECISION: D020
pub fn check(
    context: &Context,
    candidate: &Candidate<'_>,
    listed: &str,
) -> Result<BTreeSet<String>> {
    let Some(repository) = Repository::discover(candidate.root)? else {
        return Ok(BTreeSet::new());
    };
    let Checked { parents, fork } = revisions(context, &repository, candidate.revision)?;
    let unlisted = fork.as_ref().filter(|fork| !parents.contains(fork));
    let current = Current::read(context)?;
    let mut issued = Catalog::ALL.map(|_| Issued::default());
    let mut named = BTreeSet::new();
    for revision in parents.iter().chain(unlisted) {
        let mut prior = Snapshot::load(context, &repository, revision)?;
        let parent = parents.contains(revision);
        let forked = fork.as_ref() == Some(revision);
        'catalogs: for (catalog, issued) in Catalog::ALL.into_iter().zip(&mut issued) {
            let Some(text) = prior.text(&prior.path(&catalog.index()))? else {
                continue 'catalogs;
            };
            let earlier = catalog::earlier(&text, catalog);
            preserved(&current, &mut prior, catalog, &earlier)?;
            if forked {
                unspent(&current.memory, catalog, &earlier)?;
            }
            if parent {
                issued.add(earlier);
            }
        }
        if parent {
            named.extend(prior.names(listed));
        }
    }
    for (catalog, issued) in Catalog::ALL.into_iter().zip(&issued) {
        numbered(&current.memory, catalog, issued)?;
    }
    Ok(named)
}

pub fn merged(
    context: &Context,
    candidate: &Candidate<'_>,
    listed: &str,
) -> Result<BTreeSet<String>> {
    let Some(repository) = Repository::discover(candidate.root)? else {
        return Ok(BTreeSet::new());
    };
    let Checked { parents, fork } = revisions(context, &repository, candidate.revision)?;
    let revision = candidate.revision.map(|name| repository.resolve(name));
    let revision = revision.transpose()?;
    let bases = base_tips(context, &repository)?;
    let on_base = revision.is_some() && fork == revision;
    let only_parents = on_base || bases.is_empty();
    let compared = if only_parents { parents } else { bases };
    let mut names = BTreeSet::new();
    for revision in compared {
        names.extend(Snapshot::load(context, &repository, &revision)?.names(listed));
    }
    Ok(names)
}

fn base_tips(context: &Context, repository: &Repository<'_>) -> Result<Vec<String>> {
    let git = &context.config.git;
    let base = &git.base;
    let fetched = git.remote.iter();
    let fetched = fetched.map(|remote| format!("refs/remotes/{remote}/{base}"));
    let mut arguments = vec![
        "for-each-ref".to_owned(),
        "--format=%(objectname)".to_owned(),
        format!("refs/heads/{base}"),
    ];
    arguments.extend(fetched);
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let listed = String::from_utf8(repository.run(&arguments)?)?;
    Ok(listed.lines().map(str::to_owned).collect())
}

fn revisions(
    context: &Context,
    repository: &Repository<'_>,
    candidate: Option<&str>,
) -> Result<Checked> {
    let (parents, tip) = match candidate {
        Some(revision) => (repository.parents(revision)?, Some(revision.to_owned())),
        None => {
            let head = repository.head()?;
            (head.iter().cloned().collect(), head)
        }
    };
    let fork = match tip {
        Some(tip) => repository.fork(Revisions {
            from: &context.config.git.base,
            to: &tip,
        })?,
        None => None,
    };
    Ok(Checked { parents, fork })
}

fn unspent(memory: &Path, catalog: Catalog, base: &Earlier) -> Result<()> {
    let known: HashSet<&str> = base.entries.iter().map(|entry| entry.id.as_str()).collect();
    let rows = catalog::index(memory, catalog)?.rows;
    let issued = |row: &&Row| {
        let number = catalog.number(&row.id);
        number.is_some_and(|number| number < base.next)
    };
    let reissued = rows
        .iter()
        .filter(|row| !known.contains(row.id.as_str()))
        .find(issued);
    if let Some(row) = reissued {
        bail!(
            "{id}: the base already issued this number, and a cancelled one is not issued again; the new record must be {next} or later",
            id = row.id,
            next = catalog.id(base.next)
        );
    }
    Ok(())
}

fn numbered(memory: &Path, catalog: Catalog, issued: &Issued) -> Result<()> {
    let Some(next) = issued.next else {
        return Ok(());
    };
    let current = catalog::index(memory, catalog)?;
    let mut added: Vec<u32> = current
        .rows
        .iter()
        .filter(|row| !issued.ids.contains(&row.id))
        .filter_map(|row| catalog.number(&row.id))
        .collect();
    added.sort_unstable();
    let mut expected = next;
    for number in added {
        ensure!(
            number == expected,
            "{id}: numbers only grow and a cancelled one is not issued again; the new record must be {expected}",
            id = catalog.id(number),
            expected = catalog.id(expected)
        );
        expected = expected.saturating_add(1);
    }
    ensure!(
        current.next == expected,
        "{index}: the line must read `{NEXT}{expected}`",
        index = catalog.index(),
        expected = catalog.id(expected)
    );
    Ok(())
}

fn preserved(
    current: &Current,
    prior: &mut Snapshot<'_>,
    catalog: Catalog,
    earlier: &Earlier,
) -> Result<()> {
    let rows = catalog::index(&current.memory, catalog)?.rows;
    let kept: Vec<(&Entry, &Row)> = earlier
        .entries
        .iter()
        .filter_map(|entry| Some((entry, rows.iter().find(|row| row.id == entry.id)?)))
        .collect();
    let paths: Vec<String> = kept
        .iter()
        .map(|(entry, _)| prior.path(&catalog.detail(&entry.id)))
        .collect();
    prior.read_ahead(&paths)?;
    'records: for ((entry, row), path) in kept.into_iter().zip(paths) {
        let Some(before) = prior.text(&path)? else {
            continue 'records;
        };
        let after = fs::read_to_string(current.memory.join(&row.detail))?;
        let versions = Versions {
            before: &before,
            after: &after,
            earlier: entry,
            row,
        };
        let unchanged = versions.kept(current, catalog);
        ensure!(
            unchanged,
            "{id}: a committed choice or rule is not rewritten; cancel it and record a new one. Only a line naming a cancelled number may change",
            id = entry.id
        );
    }
    Ok(())
}

struct Versions<'a> {
    before: &'a str,
    after: &'a str,
    earlier: &'a Entry,
    row: &'a Row,
}

impl Versions<'_> {
    fn kept(&self, current: &Current, catalog: Catalog) -> bool {
        let sections = match catalog {
            Catalog::Decisions => decided(self.before),
            Catalog::Invariants => ruled(self.before),
        };
        let converted = sections.is_empty();
        let phrased =
            self.earlier.phrase == self.row.cells[1] || current.cancels(&self.earlier.phrase);
        let worded = sections.iter().all(|section| {
            let before = kept_lines(self.before, section);
            let after = kept_lines(self.after, section);
            before.len() == after.len()
                && before
                    .iter()
                    .zip(&after)
                    .all(|(old, new)| old == new || current.cancels(old))
        });
        let preserved = phrased && worded && self.titled(current, catalog);
        converted || preserved
    }

    fn titled(&self, current: &Current, catalog: Catalog) -> bool {
        let [before, after] =
            [self.before, self.after].map(|detail| detail.lines().next().unwrap_or_default());
        let misnamed = !catalog.heads(Heading {
            line: before,
            id: &self.earlier.id,
        });
        before == after || misnamed || current.cancels(before)
    }
}

fn decided(detail: &str) -> Vec<String> {
    let sections: Vec<&str> = record::lines(detail).map(|line| line.section).collect();
    let written = sections.contains(&"Решение");
    let mut kept: Vec<String> = sections
        .into_iter()
        .filter(|section| written && !section.is_empty() && *section != record::EXCEPTIONS)
        .map(str::to_owned)
        .collect();
    kept.dedup();
    kept
}

fn ruled(detail: &str) -> Vec<String> {
    ["Predicate", record::WHY]
        .into_iter()
        .filter(|name| record::lines(detail).any(|line| line.section == *name))
        .map(str::to_owned)
        .collect()
}

fn kept_lines<'a>(detail: &'a str, section: &str) -> Vec<&'a str> {
    record::lines(detail)
        .filter(|line| line.section == section && !line.text.trim().is_empty())
        .map(|line| line.text)
        .collect()
}
