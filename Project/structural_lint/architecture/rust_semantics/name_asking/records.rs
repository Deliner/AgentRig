use super::import_meanings::ImportMeanings;
use crate::structural_lint::architecture::rust_semantics::meaning::{
    Embedded, Link, Meaning, Noted, Place, Unopened,
};
use std::{
    collections::{BTreeSet, HashSet},
    mem::take,
    path::Path,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Arm<'a> {
    pub rules: Place<'a>,
    pub index: usize,
}

pub struct OfAnArm<'a> {
    pub arm: Arm<'a>,
    pub told: Records<'a>,
}

#[derive(Default)]
pub struct Records<'a> {
    pub meaning: Meaning<'a>,
    pub found: BTreeSet<Noted<'a>>,
    pub missed: BTreeSet<Noted<'a>>,
    pub lacking: BTreeSet<Vec<String>>,
    pub offered: BTreeSet<Unopened<'a>>,
    pub opened: BTreeSet<Unopened<'a>>,
    pub imports: ImportMeanings<'a>,
    pub called: BTreeSet<Arm<'a>>,
    pub uncalled: Vec<OfAnArm<'a>>,
}

impl<'a> Records<'a> {
    pub fn uses(&mut self, link: Link<'a>) {
        self.meaning.uses.insert(link);
    }

    pub fn embeds(&mut self, embedded: Embedded<'a>) {
        self.meaning.embedded.insert(embedded);
    }

    pub fn gap(&mut self, gap: Noted<'a>) {
        self.meaning.gaps.insert(gap);
    }

    pub fn add(&mut self, other: Self) {
        let Self {
            meaning,
            found,
            missed,
            lacking,
            offered,
            opened,
            imports,
            called,
            uncalled,
        } = other;
        self.meaning.add(meaning);
        self.found.extend(found);
        self.missed.extend(missed);
        self.lacking.extend(lacking);
        self.offered.extend(offered);
        self.opened.extend(opened);
        self.imports.add(imports);
        self.called.extend(called);
        self.uncalled.extend(uncalled);
    }

    pub fn joined(copies: Vec<Self>) -> Self {
        let found = copies.iter().flat_map(|copy| copy.found.iter().cloned());
        let found = BTreeSet::from_iter(found);
        let failing = copies.iter().map(|copy| {
            let missed = copy.missed.difference(&copy.found);
            let missed = missed.filter(|name| found.contains(name));
            HashSet::from_iter(missed.map(|name| name.place.file))
        });
        let failing: Vec<HashSet<&Path>> = failing.collect();
        let built = copies.iter().zip(&failing).flat_map(|(copy, failing)| {
            let places = copy.found.iter().map(|name| name.place);
            places.filter(|place| !failing.contains(place.file))
        });
        let built: HashSet<_> = built.collect();
        let mut joined = Self::default();
        for (mut copy, failing) in copies.into_iter().zip(failing) {
            let holds = |place: &Place<'a>| !failing.contains(place.file) || !built.contains(place);
            copy.meaning.outside.retain(|named| holds(&named.place));
            copy.meaning.uses.retain(|link| holds(&link.place));
            joined.add(copy);
        }
        joined
    }

    pub fn read_uncalled(&mut self, called: &BTreeSet<Arm<'a>>) {
        for OfAnArm { arm, told } in take(&mut self.uncalled) {
            let read = !called.contains(&arm);
            if read {
                self.add(told);
            }
        }
    }

    pub fn finished(&mut self) -> Meaning<'a> {
        let found = take(&mut self.found);
        let missed = take(&mut self.missed).into_iter();
        let missed = missed.filter(|name| !found.contains(name));
        let gaps = missed.map(|Noted { place, text }| Noted {
            place,
            text: format!(
                "unresolved Rust name {text}; imported, generated or lexical bindings require analysis"
            ),
        });
        self.meaning.gaps.extend(gaps);
        let unopened = take(&mut self.offered).into_iter();
        let unopened = unopened.filter(|item| !self.opened.contains(item));
        self.meaning.unopened.extend(unopened);
        take(&mut self.meaning)
    }
}
