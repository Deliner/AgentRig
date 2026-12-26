use super::name_query::{Asker, Binding, Located, Query, Wanted};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::{PathEnd, RustImport, prelude_origin};
use crate::structural_lint::architecture::resolution::resolved::Resolved;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeSet;

struct Route<'p> {
    parts: &'p [&'p str],
    end: PathEnd,
}

impl Rust<'_> {
    pub fn exported(&self, path: &str, end: PathEnd) -> Result<Resolved> {
        let mut query = Query::new(Asker::OtherCrate);
        let found = self.written_path(&[], Wanted { path, end }, &mut query)?;
        self.result(query.answer(found)?)
    }

    pub(super) fn path_result(&self, wanted: Wanted<'_>, scope: &[String]) -> Result<Resolved> {
        let module = self
            .modules
            .get(scope)
            .context("Rust module scope is unresolved")?;
        self.result(self.located(wanted, scope, Asker::File(&module.file))?)
    }

    pub(super) fn located(
        &self,
        wanted: Wanted<'_>,
        scope: &[String],
        asker: Asker<'_>,
    ) -> Result<Located> {
        let mut query = Query::new(asker);
        let found = self.path(scope, wanted, &mut query)?;
        query.answer(found)
    }

    fn result(&self, located: Located) -> Result<Resolved> {
        match located {
            Located::Module(module) | Located::Item(module) => self.module_result(&module),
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
        wanted: Wanted<'_>,
        query: &mut Query<'_>,
    ) -> Result<Option<Located>> {
        let earlier = query.failure.take();
        let located = query.within(scope, |query| self.written_path(scope, wanted, query))?;
        let found = located.is_some();
        query.failure = match found {
            true => earlier,
            false => earlier.or(query.failure.take()),
        };
        Ok(located)
    }

    fn written_path(
        &self,
        scope: &[String],
        wanted: Wanted<'_>,
        query: &mut Query<'_>,
    ) -> Result<Option<Located>> {
        let Wanted { path, end } = wanted;
        let parts: Vec<_> = path.trim_start_matches("::").split("::").collect();
        ensure!(
            parts.iter().all(|part| !part.is_empty()),
            "empty Rust path component"
        );
        let absolute_external = path.starts_with("::");
        if absolute_external {
            return self.external_path(path).map(Some);
        }
        let first = Binding {
            module: scope,
            name: parts[0],
            end: component_end(&parts[1..], end),
        };
        let external = !matches!(parts[0], "crate" | "self" | "super") && self.external_name(first);
        if external {
            return self.external_path(path).map(Some);
        }
        let (mut module, start) = match parts[0] {
            "crate" => (Vec::new(), 1),
            "self" => (scope.to_vec(), 1),
            _ => (scope.to_vec(), 0),
        };
        let mut parts = &parts[start..];
        while parts.first() == Some(&"super") {
            ensure!(module.pop().is_some(), "super escapes the crate root");
            parts = &parts[1..];
        }
        self.walk(module, Route { parts, end }, query)
    }

    fn walk(
        &self,
        mut module: Vec<String>,
        route: Route<'_>,
        query: &mut Query<'_>,
    ) -> Result<Option<Located>> {
        for (index, name) in route.parts.iter().enumerate() {
            let rest = &route.parts[index + 1..];
            let binding = Binding {
                module: &module,
                name,
                end: component_end(rest, route.end),
            };
            let found = match self.bound(binding, query)? {
                Some(found) => Some(found),
                // DECISION: D136
                None => self.guessed(binding, query)?,
            };
            match found {
                Some(Located::Module(inner)) => module = inner,
                Some(Located::Item(owner)) => return Ok(Some(Located::Item(owner))),
                Some(Located::External(origin)) => {
                    let origin = [&[origin.as_str()], rest].concat().join("::");
                    return Ok(Some(Located::External(origin)));
                }
                None => {
                    query.fail(format!(
                        "unresolved Rust name {name}; imported, generated or lexical bindings require analysis",
                        name = binding.key().join("::")
                    ));
                    return Ok(None);
                }
            }
        }
        Ok(Some(Located::Module(module)))
    }

    // DECISION: D136
    fn guessed(&self, binding: Binding<'_>, query: &mut Query<'_>) -> Result<Option<Located>> {
        let Binding { module, name, .. } = binding;
        let globs = self.glob_sources(module, query)?;
        let doubtful = query.failure.is_some();
        if doubtful {
            return Ok(None);
        }
        let prelude = (!globs.is_empty()).then(|| prelude_origin(name)).flatten();
        if let Some(origin) = prelude {
            return Ok(Some(Located::External(origin)));
        }
        let generated_here = self.generated.contains(module);
        if generated_here {
            return Ok(Some(Located::Item(module.to_vec())));
        }
        let generated = globs.iter().find_map(|glob| self.generated_module(glob));
        let found = generated.or_else(|| external_glob(&globs, name));
        Ok(found.map(|found| self.reexport(module, found, query)))
    }

    // DECISION: D136
    fn generated_module(&self, glob: &Located) -> Option<Located> {
        match glob {
            Located::Module(target) => self
                .generated
                .contains(target)
                .then(|| Located::Item(target.clone())),
            Located::Item(_) | Located::External(_) => None,
        }
    }

    // DECISION: D136
    fn glob_sources(&self, scope: &[String], query: &mut Query<'_>) -> Result<Vec<Located>> {
        let mut key = scope.to_vec();
        key.push("*".into());
        let sources = query.once(key, PathEnd::Module, |query| {
            let globs = self.visible_globs(scope, query);
            query.within(scope, |query| self.sources_of(&globs, scope, query))
        });
        sources.unwrap_or_else(|| Ok(Vec::new()))
    }

    // DECISION: D136
    fn sources_of(
        &self,
        globs: &[&RustImport],
        scope: &[String],
        query: &mut Query<'_>,
    ) -> Result<Vec<Located>> {
        let mut sources = Vec::new();
        for glob in globs {
            let wanted = Wanted {
                path: &glob.path,
                end: PathEnd::Module,
            };
            let found = self.path(scope, wanted, query)?;
            let nested = match &found {
                Some(Located::Module(target)) => self.glob_sources(target, query)?,
                Some(Located::Item(_) | Located::External(_)) | None => Vec::new(),
            };
            sources.extend(found);
            sources.extend(nested);
        }
        Ok(sources)
    }

    pub(super) fn reexport(
        &self,
        owner: &[String],
        imported: Located,
        query: &Query<'_>,
    ) -> Located {
        let facade = &self.modules[owner].file;
        let stops = match &imported {
            Located::Module(_) => false,
            Located::Item(_) => query.asker.stops_at_item(facade),
            Located::External(_) => query.asker.stops_at_external(facade),
        };
        if stops {
            return Located::Item(owner.to_vec());
        }
        imported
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

    fn external_name(&self, binding: Binding<'_>) -> bool {
        self.external.contains(binding.name) && !self.binds(binding)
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

fn component_end(rest: &[&str], end: PathEnd) -> PathEnd {
    match rest.is_empty() {
        true => end,
        false => PathEnd::Module,
    }
}

// DECISION: D136
fn external_glob(globs: &[Located], name: &str) -> Option<Located> {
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
    Some(Located::External(path.clone()))
}
