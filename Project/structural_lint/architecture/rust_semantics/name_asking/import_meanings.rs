use crate::structural_lint::architecture::rust_semantics::{
    meaning::{Link, Place, TestCode},
    name_resolution::{LineWords, Sure},
};
use hir_def::per_ns::Namespace;
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct WrittenLine<'a> {
    pub place: Place<'a>,
    pub words: LineWords,
    pub call: Option<Place<'a>>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Passed<'a> {
    pub line: WrittenLine<'a>,
    pub space: Namespace,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Used<'a> {
    pub passed: Passed<'a>,
    pub at: Place<'a>,
}

impl Used<'_> {
    fn counts(&self, test_code: &TestCode) -> bool {
        let Self { passed, at } = self;
        let is_a_test = |place: &Place<'_>| {
            let mut tests = test_code.get(place.file).into_iter().flatten();
            tests.any(|range| range.contains(&place.offset))
        };
        !is_a_test(at) || is_a_test(&passed.line.place)
    }
}

#[derive(Clone)]
pub struct Offer<'a> {
    pub passed: Passed<'a>,
    pub link: Link<'a>,
    pub sure: Sure,
}

#[derive(Default)]
pub struct ImportMeanings<'a> {
    offers: Vec<Offer<'a>>,
    used: HashSet<Used<'a>>,
}

impl<'a> ImportMeanings<'a> {
    pub fn offer(&mut self, offer: Offer<'a>) {
        self.offers.push(offer);
    }

    pub fn pass(&mut self, used: Used<'a>) {
        self.used.insert(used);
    }

    pub fn add(&mut self, other: Self) {
        let Self { offers, used } = other;
        self.offers.extend(offers);
        self.used.extend(used);
    }

    pub fn links(self, test_code: &TestCode) -> Vec<Link<'a>> {
        let Self { offers, used } = self;
        let counted = used.iter().filter(|used| used.counts(test_code));
        let passed: HashSet<_> = counted.map(|used| &used.passed).collect();
        let used: HashSet<_> = passed.iter().map(|passed| &passed.line).collect();
        let own = offers.iter().filter(|offer| offer.sure < Sure::Outside);
        let own: HashSet<_> = own.map(|offer| &offer.passed).collect();
        let mut surest = HashMap::new();
        for offer in &offers {
            let surest = surest.entry(&offer.passed.line).or_insert(offer.sure);
            *surest = offer.sure.min(*surest);
        }
        let counted = offers.iter().filter(|offer| {
            let line = &offer.passed.line;
            let is_surest = surest.get(line) == Some(&offer.sure);
            let of_another_build = own.contains(&offer.passed);
            match used.contains(line) {
                true => passed.contains(&offer.passed),
                false => is_surest || of_another_build,
            }
        });
        counted.map(|offer| offer.link).collect()
    }
}
