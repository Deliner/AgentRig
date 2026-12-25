use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::prelude_origin;
use crate::structural_lint::architecture::resolution::resolved::Resolved;
use anyhow::{Context, Result, bail, ensure};
use std::{collections::BTreeSet, path::Path};

pub(super) enum Located {
    Module(Vec<String>),
    Item(Item),
    External(String),
}

pub(super) struct Item {
    pub(super) module: Vec<String>,
    pub(super) name: Option<String>,
}

impl Item {
    fn unnamed(module: Vec<String>) -> Self {
        Self { module, name: None }
    }

    fn found(module: Vec<String>, parts: &[&str]) -> Self {
        let name = match parts {
            [name] => Some((*name).to_owned()),
            _ => None,
        };
        Self { module, name }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Asker<'a> {
    File(&'a Path),
    OtherCrate,
    Definition,
    Container,
}

impl Asker<'_> {
    fn stops_at_item(&self, facade: &Path) -> bool {
        match self {
            Self::File(source) => *source != facade,
            Self::OtherCrate => true,
            Self::Definition | Self::Container => false,
        }
    }

    fn stops_at_external(&self, facade: &Path) -> bool {
        match self {
            Self::File(source) => *source != facade,
            Self::OtherCrate | Self::Definition | Self::Container => false,
        }
    }

    fn seeks_item(self) -> bool {
        match self {
            Self::Definition => true,
            Self::File(_) | Self::OtherCrate | Self::Container => false,
        }
    }

    fn leading_to(self, suffix: &[&str]) -> Self {
        match self {
            Self::Definition if !suffix.is_empty() => Self::Container,
            Self::File(_) | Self::OtherCrate | Self::Definition | Self::Container => self,
        }
    }
}

pub(super) struct Query<'a> {
    pub(super) asker: Asker<'a>,
    pub(super) written: Vec<String>,
    pub(super) visiting: BTreeSet<Vec<String>>,
}

impl<'a> Query<'a> {
    pub(super) fn new(asker: Asker<'a>, scope: &[String]) -> Self {
        Self {
            asker,
            written: scope.to_vec(),
            visiting: BTreeSet::new(),
        }
    }
}

impl Rust<'_> {
    pub fn exported(&self, path: &str) -> Result<Resolved> {
        self.asked(path, &[], Asker::OtherCrate)
    }

    pub(super) fn path_result(&self, path: &str, scope: &[String]) -> Result<Resolved> {
        let module = self
            .modules
            .get(scope)
            .context("Rust module scope is unresolved")?;
        self.asked(path, scope, Asker::File(&module.file))
    }

    pub(super) fn definition(&self, path: &str, scope: &[String]) -> Result<Located> {
        self.path(scope, path, &mut Query::new(Asker::Definition, scope))
    }

    pub(super) fn container(&self, path: &str, scope: &[String]) -> Result<Located> {
        self.path(scope, path, &mut Query::new(Asker::Container, scope))
    }

    fn asked(&self, path: &str, scope: &[String], asker: Asker<'_>) -> Result<Resolved> {
        match self.path(scope, path, &mut Query::new(asker, scope))? {
            Located::Module(module) => self.module_result(&module),
            Located::Item(item) => self.module_result(&item.module),
            Located::External(path) => Ok(Resolved {
                files: BTreeSet::new(),
                initializers: BTreeSet::new(),
                external: Some(path),
            }),
        }
    }

    pub(super) fn path(
        &self,
        scope: &[String],
        path: &str,
        query: &mut Query<'_>,
    ) -> Result<Located> {
        let outer = std::mem::replace(&mut query.written, scope.to_vec());
        let located = self.written_path(scope, path, query);
        query.written = outer;
        located
    }

    fn written_path(&self, scope: &[String], path: &str, query: &mut Query<'_>) -> Result<Located> {
        let parts: Vec<_> = path.trim_start_matches("::").split("::").collect();
        ensure!(
            parts.iter().all(|part| !part.is_empty()),
            "empty Rust path component"
        );
        let absolute_external = path.starts_with("::");
        if absolute_external {
            return self.external_path(path);
        }
        let external =
            !matches!(parts[0], "crate" | "self" | "super") && self.external_name(scope, parts[0]);
        if external {
            return self.external_path(path);
        }
        let (mut module, start) = match parts[0] {
            "crate" => (Vec::new(), 1),
            "self" => (scope.to_vec(), 1),
            _ => (scope.to_vec(), 0),
        };
        let mut suffix = &parts[start..];
        while suffix.first() == Some(&"super") {
            ensure!(module.pop().is_some(), "super escapes the crate root");
            suffix = &suffix[1..];
        }
        self.walk(module, suffix, query)
    }

    fn walk(
        &self,
        mut module: Vec<String>,
        parts: &[&str],
        query: &mut Query<'_>,
    ) -> Result<Located> {
        for (index, part) in parts.iter().enumerate() {
            let mut key = module.clone();
            key.push((*part).into());
            let item = self.items.contains(&key);
            let sought = item && index + 1 == parts.len() && query.asker.seeks_item();
            if sought {
                return Ok(Located::Item(Item::found(module, &parts[index..])));
            }
            let inside = query.written.starts_with(&module);
            let child_module = self
                .modules
                .get(&key)
                .is_some_and(|child| inside || !child.private);
            if child_module {
                module = key;
                continue;
            }
            let imported = self.imports.contains_key(&key);
            if imported {
                return self.import(&key, &parts[index + 1..], query);
            }
            if item {
                return Ok(Located::Item(Item::found(module, &parts[index..])));
            }
            // DECISION: D136
            return self.unbound(module, &parts[index..], query);
        }
        Ok(Located::Module(module))
    }

    // DECISION: D136
    fn unbound(
        &self,
        module: Vec<String>,
        parts: &[&str],
        query: &mut Query<'_>,
    ) -> Result<Located> {
        let name = parts[0];
        let globs = self.glob_sources(&module, query)?;
        let shown = glob_module(&globs, |target| self.shows(target, name));
        let bound = shown.or_else(|| glob_module(&globs, |target| self.binds(target, name)));
        if let Some(target) = bound {
            let asker = query.asker;
            query.asker = asker.leading_to(&parts[1..]);
            let found = self.walk(target, &parts[..1], query)?;
            query.asker = asker;
            return self.reexport(&module, found, &parts[1..], query);
        }
        let prelude = (!globs.is_empty())
            .then(|| prelude_origin(&parts.join("::")))
            .flatten();
        if let Some(origin) = prelude {
            return Ok(Located::External(origin));
        }
        let generated_here = self.generated.contains(&module);
        if generated_here {
            return Ok(Located::Item(Item::unnamed(module)));
        }
        if let Some(target) = glob_module(&globs, |target| self.generated.contains(target)) {
            let generated = Located::Item(Item::unnamed(target));
            return self.reexport(&module, generated, &parts[1..], query);
        }
        if let Some(path) = external_glob(&globs, name) {
            let found = Located::External(path);
            return self.reexport(&module, found, &parts[1..], query);
        }
        bail!(
            "unresolved Rust name {}; imported, generated or lexical bindings require analysis",
            [module.as_slice(), &[name.to_owned()]].concat().join("::")
        );
    }

    // DECISION: D136
    pub(super) fn glob_sources(
        &self,
        scope: &[String],
        query: &mut Query<'_>,
    ) -> Result<Vec<Located>> {
        let mut key = scope.to_vec();
        key.push("*".into());
        let cyclic = !query.visiting.insert(key.clone());
        if cyclic {
            return Ok(Vec::new());
        }
        let asker = query.asker;
        query.asker = asker.leading_to(&["*"]);
        let mut sources = Vec::new();
        for glob in self.globs.get(scope).into_iter().flatten() {
            let found = self.path(scope, glob, query)?;
            let nested = match &found {
                Located::Module(target) => self.glob_sources(target, query)?,
                Located::Item(_) | Located::External(_) => Vec::new(),
            };
            sources.push(found);
            sources.extend(nested);
        }
        query.asker = asker;
        query.visiting.remove(&key);
        Ok(sources)
    }

    fn shows(&self, module: &[String], name: &str) -> bool {
        let key = [module, &[name.to_owned()]].concat();
        let open = self.modules.get(&key).is_some_and(|child| !child.private);
        open || self.shown.contains(&key)
    }

    pub(super) fn binds(&self, module: &[String], name: &str) -> bool {
        let mut key = module.to_vec();
        key.push(name.into());
        self.modules.contains_key(&key)
            || self.items.contains(&key)
            || self.imports.contains_key(&key)
    }

    fn import(&self, key: &[String], suffix: &[&str], query: &mut Query<'_>) -> Result<Located> {
        let (_, owner) = key.split_last().context("empty Rust import alias")?;
        ensure!(
            query.visiting.insert(key.into()),
            "cyclic Rust import alias {}",
            key.join("::")
        );
        let asker = query.asker;
        query.asker = asker.leading_to(suffix);
        let imported = self.path(owner, &self.imports[key], query);
        query.asker = asker;
        query.visiting.remove(key);
        self.reexport(owner, imported?, suffix, query)
    }

    fn reexport(
        &self,
        owner: &[String],
        imported: Located,
        suffix: &[&str],
        query: &mut Query<'_>,
    ) -> Result<Located> {
        match imported {
            Located::Module(module) => self.walk(module, suffix, query),
            Located::Item(item) => {
                let through_facade = query.asker.stops_at_item(&self.modules[owner].file);
                let boundary = if through_facade {
                    owner.to_vec()
                } else {
                    item.module
                };
                let whole = suffix.is_empty();
                Ok(Located::Item(Item {
                    module: boundary,
                    name: item.name.filter(|_| whole),
                }))
            }
            Located::External(path) => {
                let through_facade = query.asker.stops_at_external(&self.modules[owner].file);
                if through_facade {
                    return Ok(Located::Item(Item::unnamed(owner.to_vec())));
                }
                let path = match suffix.is_empty() {
                    true => path,
                    false => format!("{path}::{}", suffix.join("::")),
                };
                Ok(Located::External(path))
            }
        }
    }

    pub(super) fn module_result(&self, module: &[String]) -> Result<Resolved> {
        let module = self
            .modules
            .get(module)
            .context("Rust module is unresolved")?;
        Ok(Resolved {
            files: BTreeSet::from([module.file.clone()]),
            initializers: BTreeSet::new(),
            external: None,
        })
    }

    fn external_name(&self, scope: &[String], name: &str) -> bool {
        self.external.contains(name) && !self.binds(scope, name)
    }

    fn external_path(&self, path: &str) -> Result<Located> {
        let first = path
            .trim_start_matches("::")
            .split("::")
            .next()
            .unwrap_or("");
        ensure!(
            self.external.contains(first),
            "undeclared external Rust crate {first}"
        );
        Ok(Located::External(path.into()))
    }
}

// DECISION: D136
fn external_glob(globs: &[Located], name: &str) -> Option<String> {
    let external: Vec<_> = globs
        .iter()
        .filter_map(|glob| match glob {
            Located::External(path) => Some(format!("{path}::{name}")),
            Located::Module(_) | Located::Item(_) => None,
        })
        .collect();
    let [path] = external.as_slice() else {
        return None;
    };
    Some(path.clone())
}

fn glob_module(globs: &[Located], bound: impl Fn(&[String]) -> bool) -> Option<Vec<String>> {
    globs.iter().find_map(|glob| match glob {
        Located::Module(target) if bound(target) => Some(target.clone()),
        Located::Module(_) | Located::Item(_) | Located::External(_) => None,
    })
}
