use super::name_answer::{Answer, Found, Located, Meaning};
use super::name_query::{Binding, Kind, Query, Viewer, key};
use super::resolver::Rust;
use super::use_lines::UseLine;
use crate::structural_lint::architecture::extraction::prelude_origin;
use std::{
    collections::{BTreeSet, HashMap},
    ops::ControlFlow,
};

#[derive(Clone, Copy, Default)]
enum Sought {
    #[default]
    Name,
    Rival,
}

// DECISION: D136
#[derive(Default)]
struct Reached {
    sought: Sought,
    visited: HashMap<(Vec<String>, Viewer), Answer>,
    guesses: Guesses,
}

#[derive(Clone, Default)]
struct Guesses {
    imported: Option<Found>,
    generated: Option<Located>,
    external: BTreeSet<String>,
}

pub(super) enum Further {
    Any(Answer),
    Proven,
}

impl Rust<'_> {
    pub(super) fn meaning(&self, binding: Binding<'_>, query: &Query) -> Meaning {
        let mut reached = Reached::default();
        reached.guesses.imported = self.import_guess(binding, query);
        let answer = match self.declared(binding, query) {
            ControlFlow::Break(answer) => answer,
            ControlFlow::Continue(further) => self
                .looked_further(further, binding, query, &mut reached)
                .map(|found| found.behind(binding.module)),
        };
        let guess = self.guess(binding, reached.guesses);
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
    ) -> ControlFlow<Answer, Further> {
        let Binding {
            module, key, kind, ..
        } = binding;
        let submodule = self.modules.get(key).filter(|_| kind.takes_modules());
        if let Some(submodule) = submodule {
            let within = submodule.private.then(|| module.to_vec());
            let place = Located::Module(key.to_vec());
            let found = Found {
                within,
                ..Found::at(place)
            };
            return ControlFlow::Break(query.seen(found).into());
        }
        let items = self.items.get(key).into_iter().flatten();
        let items: Vec<_> = items.filter(|item| kind.takes(item)).collect();
        let own = !items.is_empty();
        if own {
            let closed = items.iter().all(|item| item.access.private());
            let within = closed.then(|| module.to_vec());
            let place = Located::Item(module.to_vec());
            let found = Found {
                within,
                ..Found::at(place)
            };
            return ControlFlow::Break(query.seen(found).into());
        }
        self.imported(binding, query)
    }

    fn imported(&self, binding: Binding<'_>, query: &Query) -> ControlFlow<Answer, Further> {
        let Binding { module, kind, .. } = binding;
        let Some(line) = self.uses.named(binding.key) else {
            return ControlFlow::Continue(Further::Any(Answer::Absent));
        };
        let visible = query.sees(module, line.import.access);
        match (line.answer(kind, query.skipped), visible) {
            (Answer::Found(found), _) => {
                let found = line.carried(found.behind(module));
                let of_unknown_kind = match found.place {
                    Located::External(_) => true,
                    Located::Module(_) | Located::Item(_) => false,
                };
                match query.seen(found) {
                    None if of_unknown_kind => ControlFlow::Continue(Further::Proven),
                    seen => ControlFlow::Break(seen.into()),
                }
            }
            (Answer::Waiting, _) => ControlFlow::Break(Answer::Waiting),
            (Answer::Unresolved(_) | Answer::Absent, false) => {
                ControlFlow::Continue(Further::Any(Answer::Absent))
            }
            (doubt @ (Answer::Unresolved(_) | Answer::Absent), true) => {
                ControlFlow::Continue(Further::Any(doubt))
            }
        }
    }

    fn looked_further(
        &self,
        further: Further,
        binding: Binding<'_>,
        query: &Query,
        reached: &mut Reached,
    ) -> Answer {
        match further {
            Further::Any(doubt) => self.brought(binding, query, reached).or(doubt),
            Further::Proven => {
                let guesses = reached.guesses.clone();
                let answer = self.brought(binding, query, reached);
                reached.guesses = guesses;
                answer
            }
        }
    }

    fn import_guess(&self, binding: Binding<'_>, query: &Query) -> Option<Found> {
        let Binding { module, kind, .. } = binding;
        let line = self.uses.named(binding.key)?;
        let guess = line.guess(kind, query.skipped)?;
        query.seen(line.carried(guess.behind(module)))
    }

    // DECISION: D136
    fn brought(&self, binding: Binding<'_>, query: &Query, reached: &mut Reached) -> Answer {
        let mut answer = Answer::Absent;
        for line in self.uses.wildcards(binding.module) {
            let visible = query.sees(binding.module, line.import.access);
            if visible {
                answer = answer.widest(self.led_to(line, binding, query, reached));
            }
            let open = answer.open();
            if open {
                break;
            }
        }
        match (answer, reached.sought) {
            (Answer::Found(found), Sought::Name) => {
                let rivalled = self.rivalled(binding, query, &found);
                (!rivalled).then_some(found).into()
            }
            (answer, Sought::Name | Sought::Rival) => answer,
        }
    }

    fn led_to(
        &self,
        line: &UseLine<'_>,
        binding: Binding<'_>,
        query: &Query,
        reached: &mut Reached,
    ) -> Answer {
        let source = match line.answer(Kind::Container, query.skipped) {
            Answer::Found(source) => source.place,
            doubt @ (Answer::Waiting | Answer::Unresolved(_) | Answer::Absent) => return doubt,
        };
        match source {
            Located::Module(source) => {
                let module = source.as_slice();
                let key = &key(module, binding.name);
                let inner = Binding {
                    module,
                    key,
                    ..binding
                };
                let entered = self.entered(inner, &query.through(binding.module), reached);
                entered.map(|found| line.carried(found))
            }
            Located::External(source) => {
                let external = format!("{source}::{}", binding.name);
                reached.guesses.external.insert(external);
                Answer::Absent
            }
            Located::Item(_) => Answer::Absent,
        }
    }

    // DECISION: D136
    fn rivalled(&self, binding: Binding<'_>, query: &Query, found: &Found) -> bool {
        let Binding { module, .. } = binding;
        let inside = Query {
            viewer: Viewer::Module(module.to_vec()),
            skipped: query.skipped,
        };
        let mut lines = self.uses.wildcards(module).filter(|line| {
            let closed = !query.sees(module, line.import.access);
            closed || line.leads_around(module)
        });
        lines.any(|line| {
            let mut reached = Reached {
                sought: Sought::Rival,
                ..Reached::default()
            };
            match self.led_to(line, binding, &inside, &mut reached) {
                Answer::Found(rival) => {
                    let other = rival.place != found.place;
                    other && query.seen(rival).is_none()
                }
                Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => false,
            }
        })
    }

    // DECISION: D136
    fn entered(&self, binding: Binding<'_>, query: &Query, reached: &mut Reached) -> Answer {
        let Binding { module, .. } = binding;
        let visit = (module.to_vec(), query.viewer.clone());
        if let Some(answer) = reached.visited.get(&visit) {
            return answer.clone();
        }
        reached.visited.insert(visit.clone(), Answer::Absent);
        let line = self.uses.named(binding.key);
        let followed = line.is_some_and(|line| line.itself(query.skipped));
        if followed {
            return Answer::Absent;
        }
        let imported = reached.guesses.imported.take();
        reached.guesses.imported = imported.or_else(|| self.import_guess(binding, query));
        let generated = self.generated.contains(module);
        let place = generated.then(|| Located::Item(module.to_vec()));
        reached.guesses.generated = reached.guesses.generated.take().or(place);
        let answer = match self.declared(binding, query) {
            ControlFlow::Break(answer) => answer,
            ControlFlow::Continue(further) => self.looked_further(further, binding, query, reached),
        };
        reached.visited.insert(visit, answer.clone());
        answer
    }

    // DECISION: D136
    fn guess(&self, binding: Binding<'_>, guesses: Guesses) -> Option<Found> {
        let Binding { module, name, .. } = binding;
        let generated_here = self.generated.contains(module);
        let here = generated_here.then(|| Located::Item(module.to_vec()));
        let mut external = guesses.external.into_iter();
        let origin = match (external.next(), external.next()) {
            (only, None) => only,
            (_, Some(_)) => prelude_origin(name),
        };
        let place = here
            .or(guesses.generated)
            .or(origin.map(Located::External))
            .map(|place| Found::at(place).behind(module));
        guesses.imported.or(place)
    }
}
