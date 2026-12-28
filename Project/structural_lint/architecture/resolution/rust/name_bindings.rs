use super::name_answer::{Answer, Found, Located, Meaning};
use super::name_query::{Binding, Guesses, Kind, Query, Reached, Visit, key, within};
use super::resolver::Rust;
use super::use_lines::{Placed, UseLine};
use crate::structural_lint::architecture::extraction::{
    Access, Opening, RustItem, any_of, both_conditions, prelude_origin,
};
use crate::structural_lint::architecture::resolution::resolved::{Given, Origin, Outside};
use std::{
    collections::{BTreeMap, HashMap},
    mem,
    ops::ControlFlow,
};

const DISPUTES_FOLLOWED: usize = 2;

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
            ControlFlow::Break(answer) => self.or_brought(answer, binding, query, reached),
            ControlFlow::Continue(further) => self
                .looked_further(further, binding, query, reached)
                .map(|found| found.behind(binding.module)),
        }
    }

    fn or_brought(
        &self,
        answer: Answer,
        binding: Binding<'_>,
        query: &Query,
        reached: &mut Reached,
    ) -> Answer {
        let settled = !answer.conditional();
        if settled {
            return answer;
        }
        let other = self.brought(binding, query, reached);
        let written = [&answer, &other].into_iter().filter_map(Answer::conditions);
        let written = Vec::from_iter(written.cloned());
        answer.among(&written)
    }

    // DECISION: D105
    pub(super) fn brought_from_outside(&self, binding: Binding<'_>, query: &Query) -> Outside {
        let mut reached = Reached::default();
        let answer = self.known(binding, query, &mut reached);
        let Reached { mut guesses, .. } = reached;
        let external = mem::take(&mut guesses.external);
        let steady = mem::take(&mut guesses.steady);
        let made = guesses.made || self.makes(binding.key, binding.kind.namespace());
        let named = self.import_guess(binding, query).is_some();
        let given = match answer {
            _ if made => Given::Declared,
            Answer::Found(found) if !found.conditions.is_empty() => Given::Sometimes,
            Answer::Found(found) => match found.place {
                Located::Module(_) | Located::Item(_) => Given::Declared,
                Located::External(_) => Given::Imported,
            },
            Answer::Waiting | Answer::Unresolved(_) => Given::Imported,
            Answer::Absent if named => Given::Imported,
            Answer::Absent => match self.guess(binding, guesses) {
                Some(_) => Given::Guessed,
                None => Given::Absent,
            },
        };
        let origins = external.into_iter().filter(|_| !given.declared());
        let origins = origins.map(|path| Origin {
            conditional: !steady.contains(&path),
            opening: Opening::Wildcard,
            paths: self.origins(path),
        });
        Outside {
            given,
            origins: origins.collect(),
            conditions: Vec::new(),
        }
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
            let conditional = !own.conditions.is_empty();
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
        let within = within(module, submodule.access);
        let place = Located::Module(key.to_vec());
        let found = Found::declared(place, within).after(binding.round);
        let inside = query.inside(key);
        Some(match inside {
            true => found,
            false => found.under(&submodule.conditions),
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
        let access = items.iter().map(|item| item.written.access);
        let within = within(module, access.fold(Access::Private, Access::widened));
        let place = Located::Item(module.to_vec());
        let found = Found::declared(place, within).after(binding.round);
        let written = items.iter().map(|item| item.conditions.clone());
        Some(found.under(&any_of(&Vec::from_iter(written))))
    }

    // DECISION: D136
    fn replaced(&self, binding: Binding<'_>, items: &[&Placed<&RustItem>], query: &Query) -> bool {
        let line = self.uses.named(binding.key);
        let apart = line.is_some_and(|line| {
            let mut items = items.iter();
            items.all(|item| {
                let conditional = [&line.conditions, &item.conditions].map(Vec::is_empty);
                conditional == [false, false] && line.import.excludes(item.written)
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
        let absent = !visible && !line.conditions.is_empty();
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
                let earliest = led.open() && led.settles() && led.in_round(1);
                if earliest {
                    settled = line.index;
                }
                brought.insert(line.index, led);
            }
        }
        let written = brought.values().filter_map(Answer::conditions).cloned();
        let written = Vec::from_iter(written);
        let brought = brought.into_values();
        let answer = brought.fold(Answer::Absent, Answer::earliest);
        let answer = answer.among(&written);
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
        let conditions = both_conditions(source.conditions, &line.conditions);
        let module = match &source.place {
            Located::Module(module) => module,
            Located::External(origin) => {
                let path = format!("{origin}::{name}", name = binding.name);
                reached.past_the_crate(path, &conditions);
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
        let conditional = reached.conditional || !conditions.is_empty();
        let around = mem::replace(&mut reached.conditional, conditional);
        let entered = self.entered(inner, &query.through(binding.module), reached);
        reached.asking = outer;
        reached.conditional = around;
        entered.map(|found| line.carried(found).under(&conditions))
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
        let mut owners_made = ["", owner].into_iter();
        let made = owners_made.any(|owner| {
            let variant = key(module, &format!("{owner}::{name}"));
            self.made.contains_key(&variant)
        });
        made || owners.is_some_and(|owners| renamed || owners.contains(&owner))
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
                    let steady = rival.conditions.is_empty();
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
            conditional: reached.conditional,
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
        reached.guesses.made |= self.makes(binding.key, binding.kind.namespace());
        let answer = match self.declared(binding, query) {
            ControlFlow::Break(answer) => self.or_brought(answer, binding, query, reached),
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
        let origin = |origin| Found::at(Located::External(origin));
        let origin = match (external.next(), external.next()) {
            (only, None) => only.map(origin).map(Found::opened),
            (_, Some(_)) => prelude_origin(name).map(origin),
        };
        let place = here.or(guesses.generated).map(Found::at);
        let place = place.or(origin).or(guesses.variant.map(Found::at));
        let found = guesses.imported.or(place)?;
        Some(found.behind(module))
    }
}
