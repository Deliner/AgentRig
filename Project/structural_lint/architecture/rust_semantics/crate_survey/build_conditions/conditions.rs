use super::{
    condition_parts::{atoms, opposite},
    condition_texts::mentioned,
};
use crate::structural_lint::architecture::rust_semantics::meaning::{Place, Project};
use cfg::{CfgAtom, CfgExpr, CfgOptions};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Given(Vec<CfgExpr>);

impl Given {
    pub fn with(&self, own: &[CfgExpr]) -> Self {
        let others = self.0.iter().filter(|one| !own.contains(one));
        Self(others.chain(own).cloned().collect())
    }

    pub fn and(&self, other: &Self) -> Self {
        self.with(&other.0)
    }

    fn whole(self) -> CfgExpr {
        CfgExpr::All(self.0.into())
    }
}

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

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Conditional<'a> {
    pub site: Site<'a>,
    pub own: String,
}

impl<'a> Conditional<'a> {
    fn of(site: Site<'a>, given: &Given) -> Self {
        let own = given.0.last().map(CfgExpr::to_string);
        Self {
            site,
            own: own.unwrap_or_default(),
        }
    }
}

type Ways = BTreeMap<String, CfgExpr>;
type Lines<'a> = BTreeMap<Conditional<'a>, Ways>;

#[derive(Default)]
pub struct Conditions<'a> {
    pub(super) wanted: Lines<'a>,
    pub(super) left_out: Lines<'a>,
    pub(super) read: BTreeSet<Conditional<'a>>,
    mentioned: BTreeSet<CfgAtom>,
    macros: BTreeMap<String, Ways>,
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

    pub fn define(&mut self, name: String, given: Given) {
        let conditional = !given.0.is_empty();
        if conditional {
            let condition = given.whole();
            let ways = self.macros.entry(name).or_default();
            ways.insert(condition.to_string(), condition);
        }
    }

    pub fn past_the_switched_off(&self, name: &str, build: &CfgOptions) -> Given {
        let ways = self.macros.get(name).into_iter().flat_map(BTreeMap::values);
        let off = ways.filter(|way| build.check(way) == Some(false));
        Given(off.cloned().map(opposite).collect())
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
                known.entry(line.clone()).or_default().extend(ways.clone());
            }
        }
        self.read.extend(read.iter().cloned());
        self.mentioned.extend(mentioned.iter().cloned());
        for (name, ways) in macros {
            let known = self.macros.entry(name.clone()).or_default();
            known.extend(ways.clone());
        }
    }

    pub fn learn(&mut self, latest: &Self) -> bool {
        let before = self.macros.clone();
        self.read.clear();
        self.add(latest);
        self.macros != before
    }

    pub(super) fn atoms(&self) -> BTreeSet<CfgAtom> {
        let lines = self.wanted.values().chain(self.left_out.values());
        let named = lines.flat_map(BTreeMap::values).flat_map(atoms);
        named.chain(self.mentioned.iter().cloned()).collect()
    }
}

fn add_a_way<'a>(lines: &mut Lines<'a>, site: Site<'a>, given: Given) {
    let ways = lines.entry(Conditional::of(site, &given)).or_default();
    let condition = given.whole();
    ways.insert(condition.to_string(), condition);
}
