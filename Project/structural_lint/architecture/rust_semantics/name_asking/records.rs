use super::import_meanings::ImportMeanings;
use crate::structural_lint::architecture::rust_semantics::meaning::{
    Embedded, Link, Meaning, Noted, Outside, Place, Unopened,
};
use hir_def::per_ns::Namespace;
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

pub struct Called<'a> {
    pub arms: BTreeSet<Arm<'a>>,
    pub places: HashSet<Place<'a>>,
}

#[derive(PartialEq, Eq, Hash)]
pub struct Rival {
    pub path: Vec<String>,
    pub space: Namespace,
}

#[derive(Default)]
pub struct Records<'a> {
    pub meaning: Meaning<'a>,
    pub found: BTreeSet<Noted<'a>>,
    pub missed: BTreeSet<Noted<'a>>,
    pub missed_lines: BTreeSet<Noted<'a>>,
    pub prelude: BTreeSet<Outside<'a>>,
    pub wildcards: BTreeSet<Outside<'a>>,
    pub lacking: BTreeSet<Vec<String>>,
    pub rivals: HashSet<Rival>,
    pub offered: BTreeSet<Unopened<'a>>,
    pub opened: BTreeSet<Unopened<'a>>,
    pub imports: ImportMeanings<'a>,
    pub called: BTreeSet<Arm<'a>>,
    pub expanded: HashSet<Place<'a>>,
    pub uncalled: Vec<OfAnArm<'a>>,
}

struct Failing<'a> {
    by_a_name: HashSet<&'a Path>,
    by_a_line: HashSet<&'a Path>,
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
            missed_lines,
            prelude,
            wildcards,
            lacking,
            rivals,
            offered,
            opened,
            imports,
            called,
            expanded,
            uncalled,
        } = other;
        self.meaning.add(meaning);
        self.found.extend(found);
        self.missed.extend(missed);
        self.missed_lines.extend(missed_lines);
        self.prelude.extend(prelude);
        self.wildcards.extend(wildcards);
        self.lacking.extend(lacking);
        self.rivals.extend(rivals);
        self.offered.extend(offered);
        self.opened.extend(opened);
        self.imports.add(imports);
        self.called.extend(called);
        self.expanded.extend(expanded);
        self.uncalled.extend(uncalled);
    }

    pub fn joined(copies: Vec<Self>) -> Self {
        let found = copies.iter().flat_map(|copy| copy.found.iter().cloned());
        let found = BTreeSet::from_iter(found);
        let failing = copies.iter().map(|copy| copy.failing(&found));
        let failing = Vec::from_iter(failing);
        let built = copies.iter().zip(&failing).flat_map(|(copy, failing)| {
            let places = copy.found.iter().map(|name| name.place);
            places.filter(|place| !failing.by_a_name.contains(place.file))
        });
        let built: HashSet<_> = built.collect();
        let mut joined = Self::default();
        for (mut copy, failing) in copies.into_iter().zip(failing) {
            let Failing {
                by_a_name,
                by_a_line,
            } = failing;
            let elsewhere = |named: &Outside<'a>| built.contains(&named.place);
            copy.prelude
                .retain(|named| !by_a_name.contains(named.place.file) || !elsewhere(named));
            copy.wildcards
                .retain(|named| !by_a_line.contains(named.place.file) || !elsewhere(named));
            joined.add(copy);
        }
        joined
    }

    fn failing(&self, found_elsewhere: &BTreeSet<Noted<'a>>) -> Failing<'a> {
        let files = |missed: &BTreeSet<Noted<'a>>| {
            let missed = missed.difference(&self.found);
            let missed = missed.filter(|name| found_elsewhere.contains(name));
            missed.map(|name| name.place.file).collect()
        };
        Failing {
            by_a_name: files(&self.missed),
            by_a_line: files(&self.missed_lines),
        }
    }

    pub fn read_unexpanded(&mut self, called: &Called<'a>) {
        for OfAnArm { arm, mut told } in take(&mut self.uncalled) {
            let expanded = called.arms.contains(&arm);
            if expanded {
                told.leave_out(&called.places);
            }
            self.add(told);
        }
    }

    fn leave_out(&mut self, expanded: &HashSet<Place<'a>>) {
        let left = |place: &Place<'a>| !expanded.contains(place);
        self.found.retain(|name| left(&name.place));
        self.missed.retain(|name| left(&name.place));
        self.missed_lines.retain(|name| left(&name.place));
        self.prelude.retain(|named| left(&named.place));
        self.wildcards.retain(|named| left(&named.place));
        self.meaning.outside.retain(|named| left(&named.place));
        self.meaning.uses.retain(|link| left(&link.place));
        self.meaning.gaps.retain(|gap| left(&gap.place));
        let nothing_left = self.found.is_empty() && self.missed.is_empty();
        if nothing_left {
            self.lacking.clear();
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
        self.meaning.outside.append(&mut self.prelude);
        self.meaning.outside.append(&mut self.wildcards);
        let unopened = take(&mut self.offered).into_iter();
        let unopened = unopened.filter(|item| !self.opened.contains(item));
        self.meaning.unopened.extend(unopened);
        take(&mut self.meaning)
    }
}
