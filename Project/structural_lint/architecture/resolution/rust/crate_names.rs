use super::name_answer::{Answer, Found, Located};
use super::name_query::{Binding, Kind, Query, key, within};
use super::resolver::Rust;
use super::use_lines::Placed;
use crate::structural_lint::architecture::extraction::{
    Access, RustImport, name_shared_with_its_crate,
};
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
        let found = Found::declared(place, within).after(binding.round);
        let conditional = lines.iter().all(|line| line.conditional);
        Some(Found {
            conditional,
            ..found
        })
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

    // DECISION: D105
    pub(super) fn origins(&self, path: String) -> BTreeSet<String> {
        let written = path.trim_start_matches("::");
        let renamed = self.crates.iter().filter_map(|(key, lines)| {
            let rest = written.strip_prefix(&key.join("::"))?;
            let whole = rest.is_empty() || rest.starts_with("::");
            whole.then(|| {
                lines
                    .iter()
                    .map(move |line| format!("{}{rest}", line.written.path))
            })
        });
        let mut origins = BTreeSet::from_iter(renamed.flatten());
        let name = written.split("::").next().unwrap_or(written);
        let itself = origins.is_empty() || self.external.contains(name);
        origins.extend(itself.then_some(path));
        origins
    }
}
