use super::module_tree::normalize;
use super::name_answer::{Answer, Found, Located, Meaning};
use super::name_query::{Binding, Kind, Query, Viewer, key};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::{
    Brought, PathEnd, RustMacro, standard_macro,
};
use crate::structural_lint::architecture::resolution::resolved::Resolved;
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

const STANDARD: [&str; 3] = ["std", "core", "alloc"];

impl Rust<'_> {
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
        if let Some(file) = self.local_macro(&scope, &call.path) {
            return Ok(Resolved {
                files: BTreeSet::from([file.to_path_buf()]),
                initializers: BTreeSet::new(),
                external: BTreeSet::new(),
            });
        }
        let origin = match self.taken_in_a_block(call, &scope)? {
            Some(origin) => origin,
            None => self.macro_origin(&self.called(call, &scope), &scope)?,
        };
        self.require_external_macro(&origin)?;
        let resource = matches!(
            origin.as_str(),
            "std::include_str" | "core::include_str" | "std::include_bytes" | "core::include_bytes"
        );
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
            external: self.origins(origin),
        })
    }

    fn called(&self, call: &RustMacro, scope: &[String]) -> String {
        let qualified = call.path.contains("::");
        match qualified {
            true => self.taken_path(&call.path, &call.brought, scope),
            false => call.path.clone(),
        }
    }

    // DECISION: D136
    fn taken_in_a_block(&self, call: &RustMacro, scope: &[String]) -> Result<Option<String>> {
        let RustMacro { path, brought, .. } = call;
        let brought = brought.iter().filter(|_| !path.contains("::"));
        for one in brought {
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
    fn local_macro(&self, scope: &[String], name: &str) -> Option<&Path> {
        let qualified = name.contains("::");
        if qualified {
            return self.exported_macro(name);
        }
        (0..=scope.len()).rev().find_map(|depth| {
            let mut key = scope[..depth].to_vec();
            key.push(name.into());
            self.macros.get(&key).map(PathBuf::as_path)
        })
    }

    fn exported_macro(&self, path: &str) -> Option<&Path> {
        let name = path.strip_prefix("crate::")?;
        let name = Some(name).filter(|name| !name.contains("::"))?;
        let root = self.modules.get([].as_slice())?.file.as_path();
        self.exports(name).then_some(root)
    }

    fn exports(&self, name: &str) -> bool {
        let files = self.files.keys();
        let mut macros = files.flat_map(|file| &self.sources[file].rust_macros);
        macros.any(|defined| defined.access.public() && defined.name == name)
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

fn derive(name: &str) -> bool {
    matches!(
        name,
        "Clone" | "Copy" | "Debug" | "Default" | "Eq" | "Hash" | "Ord" | "PartialEq" | "PartialOrd"
    )
}
