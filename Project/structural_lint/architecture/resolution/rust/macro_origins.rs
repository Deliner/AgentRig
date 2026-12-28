use super::module_tree::normalize;
use super::name_answer::{Answer, Found, Located, Meaning};
use super::name_query::{Binding, Kind, Query, Viewer, Wanted, key};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::{
    BareName, Brought, MacroBody, PathEnd, RustMacro, standard_macro,
};
use crate::structural_lint::architecture::resolution::resolved::Resolved;
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
};

const STANDARD: [&str; 3] = ["std", "core", "alloc"];

impl<'a> Rust<'a> {
    pub(super) fn validate_expansions(&self) -> Result<()> {
        for file in self.files.keys().chain(self.included.keys()) {
            for reference in &self.sources[file].items {
                let expansion = reference.target.expansion();
                if expansion {
                    let line = reference.line;
                    let place = || format!("{file}:{line}", file = file.display());
                    self.resolve(file, &reference.target).with_context(place)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn derive_result(&self, path: &str, scope: &[String]) -> Result<Resolved> {
        let origin = self.macro_origin(path, scope)?;
        self.require_external_macro(&origin)?;
        let known = origin.split_once("::").is_some_and(|(namespace, name)| {
            let standard_derive = matches!(namespace, "std" | "core") && derive(name);
            let serde_derive = namespace == "serde" && matches!(name, "Serialize" | "Deserialize");
            standard_derive || serde_derive
        });
        ensure!(known, "Rust derive expansion is not analyzed: {origin}");
        Ok(Resolved {
            files: BTreeSet::new(),
            initializers: BTreeSet::new(),
            external: self.origins(origin),
        })
    }

    // DECISION: D136
    pub(super) fn macro_result(
        &self,
        source: &Path,
        base: &[String],
        call: &RustMacro,
    ) -> Result<Resolved> {
        let scope = [base, &call.scope].concat();
        let files = self.local_macro(&scope, &call.path);
        let local = !files.is_empty();
        if local {
            return Ok(Resolved {
                files,
                ..Resolved::default()
            });
        }
        let origins = self.called_origins(call, &scope)?;
        for origin in &origins {
            self.require_external_macro(origin)?;
        }
        let resource = origins.iter().any(|origin| takes_a_file(origin));
        let files = if resource {
            let literal = call
                .literal
                .as_ref()
                .context("resource macro needs one static unescaped string literal")?;
            let parent = source.parent().context("resource source has no parent")?;
            let target = normalize(&parent.join(literal))?;
            BTreeSet::from([target])
        } else {
            BTreeSet::new()
        };
        Ok(Resolved {
            files,
            initializers: BTreeSet::new(),
            external: origins
                .into_iter()
                .flat_map(|origin| self.origins(origin))
                .collect(),
        })
    }

    fn called_origins(&self, call: &RustMacro, scope: &[String]) -> Result<Vec<String>> {
        if let Some(origin) = self.taken_in_a_block(call, scope)? {
            return Ok(vec![origin]);
        }
        let qualified = call.path.contains("::");
        let called = match qualified {
            true => self.taken_paths(Wanted::called(&call.path), &call.brought, scope),
            false => vec![call.path.clone()],
        };
        let origins = called.iter().map(|path| self.macro_origin(path, scope));
        origins.collect()
    }

    // DECISION: D136
    fn taken_in_a_block(&self, call: &RustMacro, scope: &[String]) -> Result<Option<String>> {
        let RustMacro { path, brought, .. } = call;
        let sure = brought.iter().filter(|sure| sure.certain);
        let sure = Vec::from_iter(sure.map(|sure| format!("::{}", sure.named)));
        let bare = brought.iter().filter(|_| !path.contains("::"));
        for one in bare {
            let from_a_crate = sure.iter().any(|sure| one.named.ends_with(sure));
            if from_a_crate {
                continue;
            }
            let Some(origin) = self.foreign_macro(one, path, scope)? else {
                continue;
            };
            let guessed = standard_macro(path) || self.behind_a_crate(one, scope);
            let named = !guessed || origin.split("::").next() == Some(path);
            let mut standard = STANDARD.iter().map(|owner| format!("{owner}::{path}"));
            ensure!(
                named || standard.any(|standard| origin.trim_start_matches("::") == standard),
                "block-local macro imports require lexical resolution"
            );
            return Ok(Some(origin));
        }
        Ok(None)
    }

    fn behind_a_crate(&self, brought: &Brought, scope: &[String]) -> bool {
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let owner = self.meanings(scope, brought.owner(), &query);
        !brought.certain && owner.container.external()
    }

    fn foreign_macro(
        &self,
        brought: &Brought,
        name: &str,
        scope: &[String],
    ) -> Result<Option<String>> {
        let standard = standard_macro(name);
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let named = self.meanings(scope, &brought.named, &query);
        let Some(found) = named.container.answer.known_as() else {
            return Ok(None);
        };
        let guessed = standard && self.behind_a_crate(brought, scope);
        let origin = match self.place_of_a_macro(found, name)? {
            Located::External(_) if guessed => None,
            Located::External(origin) => {
                let possible = !standard || self.may_be_a_macro(&origin);
                possible.then_some(origin)
            }
            Located::Module(_) | Located::Item(_) => None,
        };
        Ok(origin)
    }

    fn place_of_a_macro(&self, found: Found, name: &str) -> Result<Located> {
        let Found { facades, place, .. } = found;
        let root = facades.iter().find(|facade| facade.is_empty());
        let own = match (&place, root) {
            (Located::External(origin), Some(root)) => {
                let last = origin.rsplit("::").next().unwrap_or(origin);
                let query = Query::settled(Viewer::Module(root.clone()));
                let Meaning { answer, guess } = self.meanings(root, last, &query).container;
                let given = answer.known_as().or(guess);
                let given = given.is_some_and(|given| given.place == place);
                given && self.exports(last)
            }
            (Located::External(_), None) | (Located::Module(_) | Located::Item(_), _) => false,
        };
        ensure!(!own, "Rust local macro expansion is not analyzed: {name}");
        Ok(place)
    }

    // DECISION: D136
    fn local_macro(&self, scope: &[String], name: &str) -> BTreeSet<PathBuf> {
        let qualified = name.contains("::");
        if qualified {
            return self.exported_macro(scope, name);
        }
        let mut owners = (0..=scope.len()).rev().map(|depth| &scope[..depth]);
        let file = owners.find_map(|owner| self.macros.get(&key(owner, name)));
        file.into_iter().cloned().collect()
    }

    // DECISION: D136
    fn exported_macro(&self, scope: &[String], path: &str) -> BTreeSet<PathBuf> {
        let name = path.strip_prefix("crate::").into_iter();
        let owners = name.flat_map(|name| self.exporting(name));
        let around = |owner: &Vec<String>| !owner.is_empty() && scope.starts_with(owner);
        let (own, others): (Vec<_>, Vec<_>) = owners.partition(around);
        let owners = match own.is_empty() {
            true => others,
            false => own,
        };
        let files = owners.into_iter().map(|owner| {
            let shared = owner.iter().zip(scope).take_while(|(one, two)| one == two);
            let entered = owner.get(..=shared.count()).unwrap_or(&owner);
            self.modules[entered].file.clone()
        });
        files.collect()
    }

    fn exporting(&self, name: &str) -> impl Iterator<Item = Vec<String>> {
        self.files.iter().flat_map(move |(file, base)| {
            let macros = self.sources[file].rust_macros.iter();
            let named = macros.filter(move |one| one.access.public() && one.name == name);
            named.map(|one| [base.as_slice(), &one.scope].concat())
        })
    }

    fn exports(&self, name: &str) -> bool {
        self.exporting(name).next().is_some()
    }

    // DECISION: D105
    pub(super) fn names_made_by_macros(&self) -> HashSet<Vec<String>> {
        let mut made = HashSet::new();
        for file in self.files.keys().chain(self.included.keys()) {
            for base in self.bases(file) {
                for text in &self.sources[file].rust_generated {
                    let module = &[base.as_slice(), &text.scope].concat();
                    let expanded = expanded(&text.calls, &self.bodies).into_iter();
                    let names = expanded.flat_map(|body| &body.makes).chain(&text.names);
                    made.extend(names.map(|name| key(module, name)));
                }
            }
        }
        made
    }

    // DECISION: D105
    pub(super) fn made_in_its_block(&self, bare: &BareName) -> bool {
        let mut expanded = expanded(&bare.calls, &self.bodies).into_iter();
        expanded.any(|body| body.makes.contains(&bare.name))
    }

    pub(super) fn macro_bodies(&self) -> HashMap<&'a str, Vec<&'a MacroBody>> {
        let mut bodies: HashMap<&str, Vec<&MacroBody>> = HashMap::new();
        for body in self.sources.values().flat_map(|file| &file.macro_bodies) {
            bodies.entry(&body.name).or_default().push(body);
        }
        bodies
    }

    fn require_external_macro(&self, origin: &str) -> Result<()> {
        let namespace = origin.split("::").next().unwrap_or(origin);
        ensure!(
            !self.local.contains_key(namespace),
            "local crate macro expansion is not analyzed: {origin}"
        );
        Ok(())
    }

    fn may_be_a_macro(&self, origin: &str) -> bool {
        let (owner, rest) = origin.split_once("::").unwrap_or((origin, ""));
        match (self.local.get(owner), STANDARD.contains(&owner)) {
            (Some(root), _) => self.opens_a_macro(root, rest),
            (None, true) => !rest.contains("::"),
            (None, false) => true,
        }
    }

    fn opens_a_macro(&self, root: &Path, path: &str) -> bool {
        let name = path.rsplit("::").next();
        let directory = root.parent();
        let inside = |file: &Path| directory.is_some_and(|directory| file.starts_with(directory));
        let files = self.sources.iter().filter(|(file, _)| inside(file));
        let mut macros = files.flat_map(|(_, source)| &source.rust_macros);
        macros.any(|defined| defined.access.public() && Some(defined.name.as_str()) == name)
    }

    fn brought_macro(&self, name: &str, module: &[String]) -> Option<String> {
        let binding = Binding {
            module,
            name,
            key: &key(module, name),
            kind: Kind::Container,
            round: 0,
        };
        let query = Query::settled(Viewer::Module(module.to_vec()));
        match self.meaning(binding, &query).answer {
            Answer::Found(found) => match found.place {
                Located::External(origin) => self.may_be_a_macro(&origin).then_some(origin),
                Located::Module(_) | Located::Item(_) => None,
            },
            Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => None,
        }
    }

    fn macro_origin(&self, path: &str, scope: &[String]) -> Result<String> {
        let builtin = standard_macro(path) || derive(path);
        // DECISION: D136
        let prelude = builtin && self.uses.named(&key(scope, path)).is_none();
        if prelude {
            let brought = standard_macro(path).then(|| self.brought_macro(path, scope));
            return Ok(brought.flatten().unwrap_or_else(|| format!("std::{path}")));
        }
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let answer = self.meanings(scope, path, &query).sought(PathEnd::Module);
        let another = |origin: &str| standard_macro(path) && !self.may_be_a_macro(origin);
        match self.place_of_a_macro(answer.found()?, path)? {
            Located::External(origin) if another(&origin) => Ok(format!("std::{path}")),
            Located::External(origin) => Ok(origin),
            Located::Module(_) if builtin => Ok(format!("std::{path}")),
            Located::Module(_) | Located::Item(_) => {
                bail!("Rust local macro expansion is not analyzed: {path}")
            }
        }
    }
}

// DECISION: D105
fn expanded<'b>(
    calls: &'b [String],
    bodies: &HashMap<&str, Vec<&'b MacroBody>>,
) -> Vec<&'b MacroBody> {
    let mut calls = Vec::from_iter(calls.iter().map(String::as_str));
    let mut expanded = Vec::new();
    let mut seen = HashSet::new();
    while let Some(name) = calls.pop() {
        let fresh = seen.insert(name);
        let called = bodies.get(name).into_iter().flatten();
        for body in called.filter(|_| fresh) {
            expanded.push(*body);
            calls.extend(body.calls.iter().map(String::as_str));
        }
    }
    expanded
}

fn takes_a_file(origin: &str) -> bool {
    matches!(
        origin,
        "std::include_str" | "core::include_str" | "std::include_bytes" | "core::include_bytes"
    )
}

fn derive(name: &str) -> bool {
    matches!(
        name,
        "Clone" | "Copy" | "Debug" | "Default" | "Eq" | "Hash" | "Ord" | "PartialEq" | "PartialOrd"
    )
}
