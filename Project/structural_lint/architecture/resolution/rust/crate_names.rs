use super::name_answer::{Answer, Found, Located};
use super::name_query::{Binding, Kind, Query, key};
use super::resolver::Rust;
use super::use_lines::Placed;
use crate::structural_lint::architecture::extraction::RustImport;
use std::{collections::BTreeSet, ops::ControlFlow};

impl Rust<'_> {
    pub(super) fn among_crates(&self, binding: Binding<'_>) -> Answer {
        match binding.kind {
            Kind::Value => Answer::Absent,
            Kind::Container => self.crate_named(binding).map_or_else(
                || Answer::Unresolved(format!("undeclared external Rust crate {}", binding.name)),
                Answer::Found,
            ),
        }
    }

    // DECISION: D105
    pub(super) fn crate_in_scope(&self, binding: Binding<'_>, query: &Query) -> Option<Found> {
        let own_item = format!("{}::", binding.name);
        let shadowed = match self.declared(binding, query) {
            ControlFlow::Continue(_) => self.opened_instead(binding, query),
            ControlFlow::Break(Answer::Found(found)) => match found.place {
                Located::External(origin) => !origin.starts_with(&own_item),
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
            (false, _) => self.crate_behind(name, self.crates.get(&key(&[], name))?),
        };
        kind.takes_modules().then(|| Found::at(place))
    }

    pub(super) fn own_name_of_a_crate(&self, binding: Binding<'_>) -> Option<Found> {
        let lines = self.crates.get(binding.key)?;
        let takes = binding.kind.takes_modules();
        let place = takes.then(|| self.crate_behind(binding.name, lines))?;
        let closed = lines.iter().all(|line| line.written.access.private());
        let within = closed.then(|| binding.module.to_vec());
        let found = Found::declared(place, within).after(binding.round);
        let conditional = lines.iter().all(|line| line.conditional);
        Some(Found {
            conditional,
            ..found
        })
    }

    fn crate_behind(&self, name: &str, lines: &[Placed<&RustImport>]) -> Located {
        let itself = lines.iter().any(|line| line.written.path == "self");
        match lines {
            _ if itself => Located::Module(Vec::new()),
            [line] if !self.external.contains(name) => Located::External(line.written.path.clone()),
            _ => Located::External(name.to_owned()),
        }
    }

    pub(super) fn names_itself(&self, key: &[String]) -> bool {
        let mut lines = self.crates.get(key).into_iter().flatten();
        lines.any(|line| line.written.path == "self")
    }

    // DECISION: D105
    pub(super) fn origins(&self, path: String) -> BTreeSet<String> {
        let written = path.trim_start_matches("::");
        let name = written.split("::").next().unwrap_or(written);
        let named = self.crates.iter().filter(|(key, _)| {
            let last = key.last();
            last.is_some_and(|last| last == name)
        });
        let renamed = named.flat_map(|(_, lines)| lines).map(|line| {
            let origin = &line.written.path;
            written.replacen(name, origin, 1)
        });
        let mut origins = BTreeSet::from_iter(renamed);
        origins.insert(path);
        origins
    }
}
