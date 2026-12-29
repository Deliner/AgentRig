use crate::structural_lint::architecture::rust_semantics::{
    meaning::{Link, Place},
    name_resolution::Sure,
};
use hir_def::per_ns::Namespace;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Passed<'a> {
    pub line: Place<'a>,
    pub space: Namespace,
}

#[derive(Clone, Copy)]
pub struct Offer<'a> {
    pub passed: Passed<'a>,
    pub link: Link<'a>,
    pub sure: Sure,
}

#[derive(Default)]
pub struct ImportMeanings<'a> {
    offers: Vec<Offer<'a>>,
    passed: HashSet<Passed<'a>>,
}

impl<'a> ImportMeanings<'a> {
    pub fn offer(&mut self, offer: Offer<'a>) {
        self.offers.push(offer);
    }

    pub fn pass(&mut self, passed: Passed<'a>) {
        self.passed.insert(passed);
    }

    pub fn add(&mut self, other: Self) {
        let Self { offers, passed } = other;
        self.offers.extend(offers);
        self.passed.extend(passed);
    }

    pub fn links(self) -> Vec<Link<'a>> {
        let Self { offers, passed } = self;
        let used: HashSet<_> = passed.iter().map(|passed| passed.line).collect();
        let mut surest = HashMap::new();
        for offer in &offers {
            let surest = surest.entry(offer.passed.line).or_insert(offer.sure);
            *surest = offer.sure.min(*surest);
        }
        let counted = offers.into_iter().filter(|offer| {
            let line = &offer.passed.line;
            match used.contains(line) {
                true => passed.contains(&offer.passed),
                false => surest.get(line) == Some(&offer.sure),
            }
        });
        counted.map(|offer| offer.link).collect()
    }
}
