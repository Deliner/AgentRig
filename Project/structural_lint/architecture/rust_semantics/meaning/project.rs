use span::Edition;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

pub const EDITION: Edition = Edition::Edition2021;

#[derive(Clone, Copy)]
pub struct Project<'a> {
    pub texts: &'a BTreeMap<PathBuf, String>,
    pub roots: &'a [PathBuf],
    pub crates: &'a BTreeMap<String, PathBuf>,
    pub external: &'a BTreeSet<String>,
    pub named: &'a BTreeSet<String>,
}
