use super::name_answer::{Answer, Found, Located, Meaning};
use super::name_query::{Binding, Kind, Query, Viewer};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::prelude_origin;
use std::{
    collections::{BTreeSet, HashSet},
    ops::ControlFlow,
};

// DECISION: D136
#[derive(Default)]
struct Reached {
    visited: HashSet<(Vec<String>, Viewer)>,
    imported: Option<Found>,
    generated: Option<Located>,
    external: BTreeSet<String>,
}

impl Rust<'_> {
    pub(super) fn meaning(&self, binding: Binding<'_>, query: &Query) -> Meaning {
        let mut reached = Reached {
            imported: self.import_guess(binding, query),
            ..Reached::default()
        };
        let answer = match self.declared(binding, query) {
            ControlFlow::Break(answer) => answer,
            ControlFlow::Continue(doubt) => self
                .brought(binding, query, &mut reached)
                .behind(binding.module)
                .or(doubt),
        };
        let guess = self.guess(binding, reached);
        Meaning { answer, guess }
    }

    // DECISION: D136
    pub(super) fn brings_nothing(&self, binding: Binding<'_>, query: &Query) -> bool {
        match self.brought(binding, query, &mut Reached::default()) {
            Answer::Absent => true,
            Answer::Found(_) | Answer::Waiting | Answer::Unresolved(_) => false,
        }
    }

    pub(super) fn declared(
        &self,
        binding: Binding<'_>,
        query: &Query,
    ) -> ControlFlow<Answer, Answer> {
        let Binding { module, kind, .. } = binding;
        let key = binding.key();
        let submodule = self.modules.get(&key).filter(|_| kind.takes_modules());
        if let Some(submodule) = submodule {
            let visible = query.inside(module) || !submodule.private;
            let seen = visible.then(|| Found::at(Located::Module(key)));
            return ControlFlow::Break(seen.into());
        }
        let items = self.items.get(&key).into_iter().flatten();
        let items: Vec<_> = items.filter(|item| kind.takes(item)).collect();
        let own = !items.is_empty();
        if own {
            let visible = items.iter().any(|item| query.sees(module, item.access));
            let seen = visible.then(|| Found::at(Located::Item(module.to_vec())));
            return ControlFlow::Break(seen.into());
        }
        self.imported(binding, query)
    }

    fn imported(&self, binding: Binding<'_>, query: &Query) -> ControlFlow<Answer, Answer> {
        let Binding { module, kind, .. } = binding;
        let Some(line) = self.uses.named(&binding.key()) else {
            return ControlFlow::Continue(Answer::Absent);
        };
        let visible = query.sees(module, line.import.access);
        let answer = line.answer(kind, query.skipped);
        match (&answer, visible) {
            (Answer::Found(_), false) => ControlFlow::Break(Answer::Absent),
            (Answer::Found(_), true) => ControlFlow::Break(answer.behind(module)),
            (Answer::Waiting, _) => ControlFlow::Break(answer),
            (Answer::Unresolved(_) | Answer::Absent, false) => {
                ControlFlow::Continue(Answer::Absent)
            }
            (Answer::Unresolved(_) | Answer::Absent, true) => ControlFlow::Continue(answer),
        }
    }

    fn import_guess(&self, binding: Binding<'_>, query: &Query) -> Option<Found> {
        let Binding { module, kind, .. } = binding;
        let line = self.uses.named(&binding.key())?;
        let visible = query.sees(module, line.import.access);
        let guess = visible.then(|| line.guess(kind, query.skipped)).flatten()?;
        Some(guess.behind(module))
    }

    // DECISION: D136
    fn brought(&self, binding: Binding<'_>, query: &Query, reached: &mut Reached) -> Answer {
        let Binding { module, name, .. } = binding;
        let mut answer = Answer::Absent;
        for line in self.uses.wildcards(module) {
            let visible = query.sees(module, line.import.access);
            let source = visible.then(|| line.answer(Kind::Container, query.skipped));
            let place = match source.unwrap_or(Answer::Absent) {
                Answer::Found(source) => source.place,
                doubt @ (Answer::Waiting | Answer::Unresolved(_) | Answer::Absent) => {
                    answer = answer.or(doubt);
                    continue;
                }
            };
            match place {
                Located::Module(source) => {
                    let module = source.as_slice();
                    let inner = Binding { module, ..binding };
                    let entered = self.entered(inner, &query.through(binding.module), reached);
                    answer = answer.or(entered);
                }
                Located::External(source) => {
                    reached.external.insert(format!("{source}::{name}"));
                }
                Located::Item(_) => {}
            }
            let known = answer.known();
            if known {
                break;
            }
        }
        answer
    }

    // DECISION: D136
    fn entered(&self, binding: Binding<'_>, query: &Query, reached: &mut Reached) -> Answer {
        let Binding { module, .. } = binding;
        let visit = (module.to_vec(), query.viewer.clone());
        let repeated = !reached.visited.insert(visit);
        let line = self.uses.named(&binding.key());
        let followed = line.is_some_and(|line| line.itself(query.skipped));
        let nothing_new = repeated || followed;
        if nothing_new {
            return Answer::Absent;
        }
        let imported = reached.imported.take();
        reached.imported = imported.or_else(|| self.import_guess(binding, query));
        let generated = self.generated.contains(module);
        let place = generated.then(|| Located::Item(module.to_vec()));
        reached.generated = reached.generated.take().or(place);
        match self.declared(binding, query) {
            ControlFlow::Break(answer) => answer,
            ControlFlow::Continue(doubt) => self.brought(binding, query, reached).or(doubt),
        }
    }

    // DECISION: D136
    fn guess(&self, binding: Binding<'_>, reached: Reached) -> Option<Found> {
        let Binding { module, name, .. } = binding;
        let generated_here = self.generated.contains(module);
        let here = generated_here.then(|| Located::Item(module.to_vec()));
        let mut external = reached.external.into_iter();
        let origin = match (external.next(), external.next()) {
            (only, None) => only,
            (_, Some(_)) => prelude_origin(name),
        };
        let place = here
            .or(reached.generated)
            .or(origin.map(Located::External))
            .map(|place| Found::at(place).behind(module));
        reached.imported.or(place)
    }
}
