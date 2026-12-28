use super::name_answer::{Answer, Found, Located};
use super::name_query::{Binding, Kind, Query, Viewer, key, within};
use super::resolver::Rust;
use super::use_lines::Placed;
use crate::structural_lint::architecture::extraction::{
    Access, Opening, RustImport, any_of, in_every_build, name_shared_with_its_crate, prelude_origin,
};
use crate::structural_lint::architecture::resolution::resolved::{Given, Outside, Reading};
use std::{collections::BTreeSet, ops::ControlFlow};

impl Rust<'_> {
    pub(super) fn among_crates(&self, binding: Binding<'_>) -> Answer {
        match binding.kind {
            Kind::Value | Kind::Constant => Answer::Absent,
            Kind::Container => self.crate_named(binding).map_or_else(
                || Answer::Unresolved(format!("undeclared external Rust crate {}", binding.name)),
                Answer::Found,
            ),
        }
    }

    // DECISION: D105
    pub(super) fn crate_in_scope(&self, binding: Binding<'_>, query: &Query) -> Option<Found> {
        let shadowed = match self.declared(binding, query) {
            ControlFlow::Continue(_) => self.opened_instead(binding, query),
            ControlFlow::Break(Answer::Found(found)) => match found.place {
                Located::External(origin) => {
                    name_shared_with_its_crate(&origin) != Some(binding.name)
                }
                Located::Module(_) | Located::Item(_) => true,
            },
            ControlFlow::Break(Answer::Waiting | Answer::Unresolved(_) | Answer::Absent) => true,
        };
        match shadowed {
            true => None,
            false => self.crate_named(binding),
        }
    }

    fn opened_instead(&self, binding: Binding<'_>, query: &Query) -> bool {
        let taken = binding.kind.takes_modules() && self.taken.contains_key(binding.name);
        taken && self.meaning(binding, query).answer.known()
    }

    pub(super) fn crate_named(&self, binding: Binding<'_>) -> Option<Found> {
        let Binding { name, kind, .. } = binding;
        let declared = self.external.contains(name);
        let place = match (declared, self.own.contains(name)) {
            (true, true) => Located::Module(Vec::new()),
            (true, false) => Located::External(name.to_owned()),
            (false, _) => {
                let key = key(&[], name);
                self.crate_behind(&key, self.crates.get(&key)?)
            }
        };
        kind.takes_modules().then(|| Found::at(place))
    }

    pub(super) fn own_name_of_a_crate(&self, binding: Binding<'_>) -> Option<Found> {
        let lines = self.crates.get(binding.key)?;
        let takes = binding.kind.takes_modules();
        let place = takes.then(|| self.crate_behind(binding.key, lines))?;
        let access = lines.iter().map(|line| line.written.access);
        let access = access.fold(Access::Private, Access::widened);
        let within = within(binding.module, access);
        let found = Found::declared(place, within);
        let written = lines.iter().map(|line| line.conditions.clone());
        Some(found.under(&any_of(&Vec::from_iter(written))))
    }

    fn crate_behind(&self, key: &[String], lines: &[Placed<&RustImport>]) -> Located {
        let name = key.join("::");
        let itself = lines.iter().any(|line| line.written.path == "self");
        match lines {
            _ if itself => Located::Module(Vec::new()),
            [line] if !self.external.contains(&name) => {
                Located::External(line.written.path.clone())
            }
            _ => Located::External(name),
        }
    }

    pub(super) fn names_itself(&self, key: &[String]) -> bool {
        let mut lines = self.crates.get(key).into_iter().flatten();
        lines.any(|line| line.written.path == "self")
    }

    // DECISION: D136
    pub(super) fn beside_the_prelude(&self, whole: Reading, scope: &[String]) -> Vec<Reading> {
        let Some((name, _)) = whole.path.split_once("::") else {
            return vec![whole];
        };
        let outer = match self.external.contains(name) {
            true => Some(format!("::{}", whole.path)),
            false => prelude_origin(&whole.path),
        };
        let declared = outer.filter(|path| {
            let owner = path.trim_start_matches("::").split("::").next();
            owner.is_some_and(|owner| self.external.contains(owner))
        });
        let Some(path) = declared else {
            return vec![whole];
        };
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let own = self.meanings(scope, name, &query).container.answer;
        let conditions = own.conditions().map(Vec::as_slice).unwrap_or_default();
        let always = conditions.is_empty();
        if always {
            return vec![whole];
        }
        let outer = Reading {
            path,
            opened: Outside::surely(Given::Imported),
            level: whole.level + 1,
        };
        let opened = whole.opened.under(conditions);
        vec![Reading { opened, ..whole }, outer]
    }

    // DECISION: D136
    pub(super) fn beside_a_crate(&self, whole: &Reading, scope: &[String]) -> Vec<Reading> {
        let Some((name, rest)) = whole.path.split_once("::") else {
            return Vec::new();
        };
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let binding = Binding {
            module: scope,
            name,
            key: &key(scope, name),
            kind: Kind::Container,
            round: 0,
        };
        let free = self.crate_in_scope(binding, &query).is_none();
        if free {
            return Vec::new();
        }
        let line = self.uses.named(binding.key);
        let named = line.and_then(|line| line.answer(binding.kind, query.skipped).place());
        let opened = match named {
            Some(Located::External(origin)) => {
                Outside::from_a_crate(self.origins(origin), Opening::Wildcard)
            }
            Some(Located::Module(_) | Located::Item(_)) | None => {
                self.brought_from_outside(binding, &query)
            }
        };
        let origins = opened.origins.iter().flat_map(|origin| &origin.paths);
        let readings = origins.map(|origin| {
            let origin = origin.trim_start_matches("::");
            let paths = BTreeSet::from([origin.to_owned()]);
            Reading {
                path: format!("::{origin}::{rest}"),
                opened: Outside::from_a_crate(paths, Opening::Wildcard),
                level: whole.level,
            }
        });
        readings.collect()
    }

    // DECISION: D105
    pub(super) fn origins(&self, path: String) -> BTreeSet<String> {
        let written = path.trim_start_matches("::");
        let renamed = self.crates.iter().flat_map(|(key, lines)| {
            let rest = written.strip_prefix(&key.join("::"));
            let rest = rest.filter(|rest| rest.is_empty() || rest.starts_with("::"));
            rest.into_iter().flat_map(move |rest| {
                let lines = lines.iter();
                lines.map(move |line| {
                    let origin = format!("{path}{rest}", path = line.written.path);
                    (origin, line.conditions.clone())
                })
            })
        });
        let (mut origins, conditions): (BTreeSet<_>, Vec<_>) = renamed.unzip();
        let name = written.split("::").next().unwrap_or(written);
        let declared = self.external.contains(name);
        let itself = match origins.is_empty() {
            true => true,
            false => declared && !in_every_build(&conditions),
        };
        origins.extend(itself.then_some(path));
        origins
    }
}
