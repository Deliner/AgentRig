use super::{condition_parts::atoms, condition_texts::mentioned};
use crate::structural_lint::architecture::rust_semantics::meaning::{Place, Project};
use cfg::{CfgAtom, CfgExpr};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Given(Vec<CfgExpr>);

impl Given {
    pub fn with(&self, own: &[CfgExpr]) -> Self {
        let own = own.iter().filter(|one| !self.0.contains(one));
        Self(self.0.iter().chain(own).cloned().collect())
    }

    pub fn and(&self, other: &Self) -> Self {
        self.with(&other.0)
    }

    fn whole(self) -> CfgExpr {
        CfgExpr::All(self.0.into())
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Conditional<'a> {
    pub text: String,
    pub place: Place<'a>,
}

impl<'a> Conditional<'a> {
    fn of(place: Place<'a>, condition: &CfgExpr) -> Self {
        let text = condition.to_string();
        Self { text, place }
    }
}

type Lines<'a> = BTreeMap<Conditional<'a>, CfgExpr>;

#[derive(Default)]
pub struct Conditions<'a> {
    pub(super) wanted: Lines<'a>,
    pub(super) left_out: Lines<'a>,
    pub(super) read: BTreeSet<Conditional<'a>>,
    mentioned: BTreeSet<CfgAtom>,
}

impl<'a> Conditions<'a> {
    pub fn mentioned_in(project: Project<'a>) -> Self {
        let texts = project.texts.values();
        Self {
            mentioned: texts.flat_map(|text| mentioned(text)).collect(),
            ..Self::default()
        }
    }

    pub fn want(&mut self, place: Place<'a>, given: Given) {
        let condition = given.whole();
        let line = Conditional::of(place, &condition);
        self.wanted.insert(line, condition);
    }

    pub fn read(&mut self, place: Place<'a>, given: Given) {
        self.want(place, given.clone());
        let line = Conditional::of(place, &given.whole());
        self.read.insert(line);
    }

    pub fn leave_out(&mut self, place: Place<'a>, given: Given) {
        let condition = given.whole();
        let line = Conditional::of(place, &condition);
        self.left_out.insert(line, condition);
    }

    pub fn add(&mut self, other: &Self) {
        let Self {
            wanted,
            left_out,
            read,
            mentioned,
        } = other;
        self.wanted.extend(wanted.clone());
        self.left_out.extend(left_out.clone());
        self.read.extend(read.iter().cloned());
        self.mentioned.extend(mentioned.iter().cloned());
    }

    pub fn read_anew(&mut self, latest: &Self) {
        self.read.clear();
        self.add(latest);
    }

    pub(super) fn atoms(&self) -> BTreeSet<CfgAtom> {
        let named = self.wanted.values().chain(self.left_out.values());
        let named = named.flat_map(atoms);
        named.chain(self.mentioned.iter().cloned()).collect()
    }
}
