use super::name_answer::{Answer, Found, Located, Meaning};
use super::name_query::{Binding, Guesses, Kind, Query, Reached, Visit, key};
use super::resolver::Rust;
use super::use_lines::{Placed, UseLine};
use crate::structural_lint::architecture::extraction::{References, RustItem, prelude_origin};
use std::{
    collections::{BTreeMap, HashMap},
    ops::ControlFlow,
};

const DISPUTES_FOLLOWED: usize = 2;

// DECISION: D105
#[derive(Default)]
pub(super) struct Outside {
    pub(super) origins: Vec<String>,
    pub(super) given: bool,
}

pub(super) enum Further {
    Any(Answer),
    Unseen(usize),
    Supposed(usize),
    Proven,
}

impl Rust<'_> {
    pub(super) fn meaning(&self, binding: Binding<'_>, query: &Query) -> Meaning {
        let mut reached = Reached::default();
        let answer = self.known(binding, query, &mut reached);
        let own = self.import_guess(binding, query);
        let guess = own.or(self.guess(binding, reached.guesses));
        Meaning { answer, guess }
    }

    fn known(&self, binding: Binding<'_>, query: &Query, reached: &mut Reached) -> Answer {
        match self.declared(binding, query) {
            ControlFlow::Break(answer) => answer,
            ControlFlow::Continue(further) => self
                .looked_further(further, binding, query, reached)
                .map(|found| found.behind(binding.module)),
        }
    }

    // DECISION: D105
    pub(super) fn brought_from_outside(&self, binding: Binding<'_>, query: &Query) -> Outside {
        let mut reached = Reached::default();
        let absent = match self.known(binding, query, &mut reached) {
            Answer::Absent => true,
            Answer::Found(_) | Answer::Waiting | Answer::Unresolved(_) => false,
        };
        let Guesses { external, made, .. } = reached.guesses;
        let given = made || self.makes(binding) || !absent;
        let origins = match given {
            true => Vec::new(),
            false => Vec::from_iter(external),
        };
        Outside { origins, given }
    }

    // DECISION: D105
    fn makes(&self, binding: Binding<'_>) -> bool {
        let written = |file: &References| file.rust_made.contains(binding.name);
        let generated = self.generated.contains(binding.module);
        let made = generated && self.sources.values().any(written);
        made || self.made.contains(binding.key)
    }

    pub(super) fn taken_names(&self) -> HashMap<String, usize> {
        let declared = self.modules.keys().chain(self.items.keys());
        let declared = declared.chain(self.variants.keys());
        let declared = declared.chain(self.crates.keys());
        let names = declared
            .chain(self.uses.names())
            .filter_map(|key| key.last());
        let mut taken = HashMap::new();
        for name in names {
            *taken.entry(name.clone()).or_default() += 1;
        }
        taken
    }

    pub(super) fn declared(
        &self,
        binding: Binding<'_>,
        query: &Query,
    ) -> ControlFlow<Answer, Further> {
        let module = self.own_module(binding, query);
        let item = self.own_item(binding, query);
        let named = self.own_name_of_a_crate(binding);
        for own in module.into_iter().chain(item).chain(named) {
            let conditional = own.conditional;
            match (query.seen(own), conditional) {
                (None, true) => {}
                (seen, _) => return ControlFlow::Break(seen.into()),
            }
        }
        self.imported(binding, query)
    }

    fn own_module(&self, binding: Binding<'_>, query: &Query) -> Option<Found> {
        let Binding { module, key, .. } = binding;
        let submodule = self.modules.get(key);
        let submodule = submodule.filter(|_| binding.kind.takes_modules())?;
        let within = submodule.access.private().then(|| module.to_vec());
        let place = Located::Module(key.to_vec());
        let found = Found::declared(place, within).after(binding.round);
        let conditional = !(submodule.conditions.is_empty() || query.inside(key));
        Some(Found {
            conditional,
            ..found
        })
    }

    fn own_item(&self, binding: Binding<'_>, query: &Query) -> Option<Found> {
        let Binding { module, kind, .. } = binding;
        let items = self.items.get(binding.key)?.iter();
        let items: Vec<_> = items.filter(|item| kind.takes(item.written)).collect();
        let absent = items.is_empty() || self.replaced(binding, &items, query);
        if absent {
            return None;
        }
        let closed = items.iter().all(|item| item.written.access.private());
        let within = closed.then(|| module.to_vec());
        let place = Located::Item(module.to_vec());
        let found = Found::declared(place, within).after(binding.round);
        let conditional = items.iter().all(|item| item.conditional);
        Some(Found {
            conditional,
            ..found
        })
    }

    // DECISION: D136
    fn replaced(&self, binding: Binding<'_>, items: &[&Placed<&RustItem>], query: &Query) -> bool {
        let line = self.uses.named(binding.key);
        let apart = line.is_some_and(|line| {
            let mut items = items.iter();
            items.all(|item| {
                let conditional = line.conditional && item.conditional;
                conditional && line.import.excludes(item.written)
            })
        });
        apart && self.imported(binding, query).is_break()
    }

    fn imported(&self, binding: Binding<'_>, query: &Query) -> ControlFlow<Answer, Further> {
        let Binding { module, kind, .. } = binding;
        let Some(line) = self.uses.named(binding.key) else {
            return ControlFlow::Continue(Further::Any(Answer::Absent));
        };
        let visible = query.sees(module, line.import.access);
        let absent = !visible && line.conditional;
        if absent {
            return ControlFlow::Continue(Further::Any(Answer::Absent));
        }
        match (line.answer(kind, query.skipped), visible) {
            (Answer::Found(found), _) => {
                let round = query.known(found.round);
                let further = match found.place {
                    Located::External(_) if line.supposes(kind) => Further::Supposed(round),
                    Located::External(_) => Further::Proven,
                    Located::Module(_) | Located::Item(_) => Further::Unseen(round),
                };
                let found = line.carried(found.behind(module)).after(binding.round);
                match query.seen(found) {
                    None => ControlFlow::Continue(further),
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
            Further::Unseen(round) | Further::Supposed(round) => {
                match self.brought(binding, query, reached) {
                    Answer::Found(late) if late.round >= round => {
                        reached.guesses.imported = Some(late);
                        Answer::Absent
                    }
                    early @ (Answer::Found(_)
                    | Answer::Waiting
                    | Answer::Unresolved(_)
                    | Answer::Absent) => early,
                }
            }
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
        let guess = line.guess(kind)?;
        query.seen(line.carried(guess.behind(module)))
    }

    // DECISION: D136
    fn brought(&self, binding: Binding<'_>, query: &Query, reached: &mut Reached) -> Answer {
        let times = self.taken.get(binding.name).copied().unwrap_or_default();
        let repeated = times > 1;
        let disputable = repeated && reached.disputed.len() < DISPUTES_FOLLOWED;
        match self.first_brought(binding, query, reached) {
            Answer::Found(found) if disputable => self.contested(binding, query, found, reached),
            answer @ (Answer::Found(_)
            | Answer::Waiting
            | Answer::Unresolved(_)
            | Answer::Absent) => answer,
        }
    }

    fn first_brought(&self, binding: Binding<'_>, query: &Query, reached: &mut Reached) -> Answer {
        let mut brought = BTreeMap::new();
        let mut awaited = false;
        let mut settled = usize::MAX;
        for line in self.uses.wildcards(binding.module) {
            let access = line.import.access;
            let visible = query.sees(binding.module, access);
            let asked = visible && line.index < settled;
            if asked {
                let led = self.led_to(line, binding, query, reached);
                awaited |= led.waits() && !access.private();
                let earliest = led.open() && led.in_round(1);
                if earliest {
                    settled = line.index;
                }
                brought.insert(line.index, led);
            }
        }
        let brought = brought.into_values();
        let answer = brought.fold(Answer::Absent, Answer::earliest);
        let may_open = awaited && !answer.open();
        match answer {
            Answer::Found(_) if may_open => Answer::Waiting,
            Answer::Found(_) | Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => answer,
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
            Answer::Found(source) => source,
            doubt @ (Answer::Waiting | Answer::Unresolved(_) | Answer::Absent) => return doubt,
        };
        let round = source.round.max(binding.round);
        let module = match &source.place {
            Located::Module(module) => module,
            Located::External(origin) => {
                let name = binding.name;
                reached.guesses.external.insert(format!("{origin}::{name}"));
                return Answer::Absent;
            }
            Located::Item(owner) => {
                let variant = self.variant_of(owner, line, binding, reached);
                return variant.map(|found| found.after(round));
            }
        };
        let key = &key(module, binding.name);
        let inner = Binding {
            module,
            key,
            round,
            ..binding
        };
        let outer = reached.asking.replace(binding.module.to_vec());
        let entered = self.entered(inner, &query.through(binding.module), reached);
        reached.asking = outer;
        entered.map(|found| line.carried(found).conditional_like(&source))
    }

    fn variant_of(
        &self,
        owner: &[String],
        line: &UseLine<'_>,
        binding: Binding<'_>,
        reached: &mut Reached,
    ) -> Answer {
        let place = Located::Item(owner.to_vec());
        let (path, name) = (&line.import.path, binding.name);
        let varies = self.varies(owner, &format!("{path}::{name}"));
        if varies {
            return Answer::Found(line.carried(Found::at(place)));
        }
        let hidden = self.generated.contains(owner);
        let guess = hidden.then_some(place);
        reached.guesses.variant = reached.guesses.variant.take().or(guess);
        Answer::Absent
    }

    // DECISION: D136
    pub(super) fn varies(&self, module: &[String], variant: &str) -> bool {
        let mut names = variant.rsplit("::");
        let name = names.next().unwrap_or(variant);
        let owner = names.next().unwrap_or_default();
        let owners = self.variants.get(&key(module, name));
        let renamed = !self.items.contains_key(&key(module, owner));
        owners.is_some_and(|owners| renamed || owners.contains(&owner))
    }

    // DECISION: D136
    fn contested(
        &self,
        binding: Binding<'_>,
        query: &Query,
        found: Found,
        reached: &mut Reached,
    ) -> Answer {
        let Binding { module, .. } = binding;
        let inside = query.from(module);
        let mut lines = self.uses.wildcards(module);
        let rival = lines.find_map(|line| {
            let led = |mut reached| self.led_to(line, binding, &inside, &mut reached);
            match led(reached.past(module)) {
                Answer::Found(rival) => {
                    let (round, place) = (rival.round, rival.place.clone());
                    let other = rival.place != found.place;
                    let steady = !rival.conditional;
                    let unseen = other && steady && query.seen(rival).is_none();
                    let returned = || led(reached.supposing(module, Some(found.clone())));
                    let hides = unseen && !returned().brings_before(&found.place, round);
                    hides.then_some(place)
                }
                Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => None,
            }
        });
        match rival {
            None => return Answer::Found(found),
            Some(Located::External(_)) => {
                let guess = &mut reached.guesses.imported;
                guess.get_or_insert_with(|| found.clone());
            }
            Some(Located::Module(_) | Located::Item(_)) => {}
        }
        self.confirmed(binding, query, found, reached)
    }

    fn comes_first(
        &self,
        binding: Binding<'_>,
        query: &Query,
        found: &Found,
        reached: &Reached,
    ) -> bool {
        let inside = query.from(binding.module);
        let asked = Binding {
            round: 0,
            ..binding
        };
        match self.first_brought(asked, &inside, &mut reached.past(binding.module)) {
            Answer::Found(first) => first.place == found.place,
            Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => false,
        }
    }

    // DECISION: D136
    fn confirmed(
        &self,
        binding: Binding<'_>,
        query: &Query,
        found: Found,
        reached: &Reached,
    ) -> Answer {
        let first = self.comes_first(binding, query, &found, reached);
        match self.agreed(binding, query, &found, reached) {
            Some(_) if first => Answer::Found(found),
            Some(other) => query.seen(other).into(),
            None => Answer::Absent,
        }
    }

    // DECISION: D136
    fn agreed(
        &self,
        binding: Binding<'_>,
        query: &Query,
        found: &Found,
        reached: &Reached,
    ) -> Option<Found> {
        let asking = reached.asking.as_deref()?;
        let key = &key(asking, binding.name);
        let asked = Binding {
            module: asking,
            key,
            ..binding
        };
        let inside = query.from(asking);
        self.uses.wildcards(asking).find_map(|line| {
            let mut reached = reached.past(binding.module);
            match self.led_to(line, asked, &inside, &mut reached) {
                Answer::Found(other) => {
                    let same = other.place == found.place;
                    same.then_some(other)
                }
                Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => None,
            }
        })
    }

    // DECISION: D136
    fn entered(&self, binding: Binding<'_>, query: &Query, reached: &mut Reached) -> Answer {
        let Binding { module, round, .. } = binding;
        let mut disputed = reached.disputed.iter();
        if let Some(disputed) = disputed.find(|disputed| disputed.module == module) {
            return disputed.gives.clone().into();
        }
        let visit = Visit {
            module: module.to_vec(),
            asking: reached.asking.clone(),
            viewer: query.viewer.clone(),
            round,
        };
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
        reached.guesses.made |= self.makes(binding);
        let answer = match self.declared(binding, query) {
            ControlFlow::Break(answer) => answer,
            ControlFlow::Continue(Further::Unseen(_)) => Answer::Absent,
            ControlFlow::Continue(Further::Supposed(_)) => {
                self.looked_further(Further::Supposed(0), binding, query, reached)
            }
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
            .or(guesses.variant)
            .map(Found::at);
        let found = guesses.imported.or(place)?;
        Some(found.behind(module))
    }
}
