use super::{
    condition_parts::{Condition, Given},
    condition_texts::mentioned,
    known_macros::{KnownMacros, Standing},
};
use crate::structural_lint::architecture::rust_semantics::meaning::{Place, Project};
use cfg::{CfgAtom, CfgOptions};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Site<'a> {
    pub place: Place<'a>,
    pub calls: BTreeSet<Place<'a>>,
}

impl<'a> Site<'a> {
    pub fn outside_a_call(place: Place<'a>) -> Self {
        Self {
            place,
            calls: BTreeSet::new(),
        }
    }
}

pub struct Call<'c, 'a> {
    pub site: Site<'a>,
    pub name: &'c str,
    pub standing: &'c Standing,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Conditional<'a> {
    pub site: Site<'a>,
    pub own: Option<Condition>,
}

impl<'a> Conditional<'a> {
    fn of(site: Site<'a>, given: &Given) -> Self {
        Self {
            site,
            own: given.conditions().last().cloned(),
        }
    }
}

pub(super) type Ways = BTreeSet<Given>;
type Lines<'a> = BTreeMap<Conditional<'a>, Ways>;

#[derive(Default)]
pub struct Conditions<'a> {
    pub(super) wanted: Lines<'a>,
    pub(super) left_out: Lines<'a>,
    pub(super) read: BTreeSet<Conditional<'a>>,
    mentioned: BTreeSet<CfgAtom>,
    macros: KnownMacros<'a>,
}

impl<'a> Conditions<'a> {
    pub fn mentioned_in(project: Project<'a>) -> Self {
        let texts = project.texts.values();
        Self {
            mentioned: texts.flat_map(|text| mentioned(text)).collect(),
            ..Self::default()
        }
    }

    pub fn want(&mut self, site: Site<'a>, given: Given) {
        add_a_way(&mut self.wanted, site, given);
    }

    pub fn read(&mut self, site: Site<'a>, given: Given) {
        self.read.insert(Conditional::of(site.clone(), &given));
        self.want(site, given);
    }

    pub fn leave_out(&mut self, site: Site<'a>, given: Given) {
        add_a_way(&mut self.left_out, site, given);
    }

    pub fn define(&mut self, name: String, reach: Vec<String>, given: Given) {
        self.macros.define(name, reach, given);
    }

    pub fn define_at(&mut self, place: Place<'a>, given: Given) {
        self.macros.define_at(place, given);
    }

    pub fn of_the_definition(&self, place: Place<'a>) -> Given {
        self.macros.of_the_definition(place)
    }

    pub fn take(&mut self, name: String) {
        self.macros.take(name);
    }

    pub fn ask_for_each_definition(&mut self, known: &Self, call: Call<'_, 'a>, given: &Given) {
        let Call {
            site,
            name,
            standing,
        } = call;
        let conditional = !given.conditions().is_empty();
        let definitions = known.macros.reaching(name, standing);
        for definition in definitions.filter(|_| conditional) {
            self.leave_out(site.clone(), given.and(&definition.when));
            self.leave_out(site.clone(), given.with(&definition.otherwise));
        }
    }

    pub fn past_the_switched_off(
        &self,
        name: &str,
        standing: &Standing,
        build: &CfgOptions,
    ) -> Given {
        let definitions = self.macros.reaching(name, standing);
        let off = definitions.filter(|definition| {
            let mut conditions = definition.when.conditions().iter();
            conditions.any(|condition| !condition.holds_in(build))
        });
        Given::all(off.map(|definition| definition.otherwise.clone()))
    }

    pub fn add(&mut self, other: &Self) {
        let Self {
            wanted,
            left_out,
            read,
            mentioned,
            macros,
        } = other;
        for (known, latest) in [(&mut self.wanted, wanted), (&mut self.left_out, left_out)] {
            for (line, ways) in latest {
                let known = known.entry(line.clone()).or_default();
                known.extend(ways.iter().cloned());
            }
        }
        self.read.extend(read.iter().cloned());
        self.mentioned.extend(mentioned.iter().cloned());
        self.macros.add(macros);
    }

    pub fn learn(&mut self, latest: &Self) -> bool {
        let before = self.macros.clone();
        self.read.clear();
        self.add(latest);
        self.macros != before
    }

    pub fn forget_the_lines(&mut self) {
        self.wanted.clear();
        self.left_out.clear();
    }

    pub(super) fn all(&self) -> BTreeSet<&Condition> {
        let lines = self.wanted.values().chain(self.left_out.values());
        lines.flatten().flat_map(Given::conditions).collect()
    }

    pub(super) fn atoms(&self) -> BTreeSet<CfgAtom> {
        let named = self.all().into_iter().flat_map(Condition::atoms);
        named.chain(&self.mentioned).cloned().collect()
    }
}

fn add_a_way<'a>(lines: &mut Lines<'a>, site: Site<'a>, given: Given) {
    let ways = lines.entry(Conditional::of(site, &given)).or_default();
    ways.insert(given);
}
