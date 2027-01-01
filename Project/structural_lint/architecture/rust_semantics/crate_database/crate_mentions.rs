use super::outside_names::Tokens;
use crate::structural_lint::architecture::rust_semantics::meaning::{Project, WHOLE_FILE};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Mentioned {
    InWork = 0,
    InTestsOnly = 1,
}

pub struct CrateMentions<'a>(BTreeMap<&'a Path, BTreeMap<&'a str, Mentioned>>);

impl<'a> CrateMentions<'a> {
    pub fn of(project: Project<'a>) -> Self {
        let files = project.texts.iter().map(|(file, text)| {
            let tokens = Tokens::of(text);
            let tests = project.test_code.get(file).map_or(&[][..], Vec::as_slice);
            let marked = Vec::from_iter(tests.iter().filter(|range| **range != WHOLE_FILE));
            let mentioned = |place: usize| match marked.iter().any(|range| range.contains(&place)) {
                true => Mentioned::InTestsOnly,
                false => Mentioned::InWork,
            };
            let crates = project.crates.keys().map(String::as_str);
            let named = crates.filter_map(|name| {
                let mentions = tokens.mentions(name).map(mentioned);
                Some((name, mentions.min()?))
            });
            (file.as_path(), named.collect())
        });
        Self(files.collect())
    }

    pub(super) fn mention(&self, reached: &BTreeSet<&Path>, name: &str) -> Option<Mentioned> {
        let named = reached.iter().filter_map(|file| self.0.get(file));
        named.filter_map(|named| named.get(name).copied()).min()
    }
}
