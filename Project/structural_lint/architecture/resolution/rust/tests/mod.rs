mod aliases;
mod compiled;
mod expansion;
mod external;
mod module_tree;

use crate::structural_lint::architecture::extraction::{
    self, PathEnd, References, Target, WrittenIn,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

fn sources(files: &[(&str, &str)]) -> BTreeMap<PathBuf, References> {
    files
        .iter()
        .map(|(path, text)| {
            (
                PathBuf::from(path),
                extraction::extract(Path::new(path), text, &BTreeSet::new()).unwrap(),
            )
        })
        .collect()
}

fn path(value: &str) -> Target {
    Target::RustPath {
        path: value.into(),
        end: PathEnd::Name,
        scope: Vec::new(),
        wildcards: Vec::new(),
        written_in: WrittenIn::Module,
    }
}

fn expected(file: &str) -> BTreeSet<PathBuf> {
    BTreeSet::from([file.into()])
}
