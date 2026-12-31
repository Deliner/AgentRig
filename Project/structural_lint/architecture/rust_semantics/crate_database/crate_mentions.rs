use super::outside_names::Tokens;
use crate::structural_lint::architecture::rust_semantics::meaning::Project;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub struct CrateMentions<'a>(BTreeMap<&'a Path, BTreeSet<&'a str>>);

impl<'a> CrateMentions<'a> {
    pub fn of(project: Project<'a>) -> Self {
        let files = project.texts.iter().map(|(file, text)| {
            let tokens = Tokens::of(text);
            let crates = project.crates.keys().map(String::as_str);
            let named = crates.filter(|name| tokens.mention(name));
            (file.as_path(), named.collect())
        });
        Self(files.collect())
    }

    pub(super) fn mention(&self, reached: &BTreeSet<&Path>, name: &str) -> bool {
        let mut named = reached.iter().filter_map(|file| self.0.get(file));
        named.any(|named| named.contains(name))
    }
}
