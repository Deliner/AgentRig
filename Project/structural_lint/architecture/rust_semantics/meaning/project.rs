use span::Edition;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::{Path, PathBuf},
};

pub const EDITION: Edition = Edition::Edition2021;

pub const WHOLE_FILE: Range<usize> = 0..usize::MAX;

pub type TestCode = BTreeMap<PathBuf, Vec<Range<usize>>>;

#[derive(Clone, Copy)]
pub struct Project<'a> {
    pub texts: &'a BTreeMap<PathBuf, String>,
    pub roots: &'a [PathBuf],
    pub crates: &'a BTreeMap<String, PathBuf>,
    pub external: &'a BTreeSet<String>,
    pub named: &'a BTreeSet<String>,
    pub test_code: &'a TestCode,
}

impl Project<'_> {
    pub fn is_a_test(&self, file: &Path) -> bool {
        let tests = self.test_code.get(file);
        tests.is_some_and(|tests| tests.contains(&WHOLE_FILE))
    }
}
