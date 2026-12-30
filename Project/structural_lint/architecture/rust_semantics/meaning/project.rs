use span::Edition;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::PathBuf,
};

pub const EDITION: Edition = Edition::Edition2021;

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
