use crate::structural_lint::architecture::contract_rules::{Dependency, Issue};
use std::{
    collections::BTreeSet,
    fmt::Display,
    path::{Path, PathBuf},
};

// DECISION: D141
#[derive(Default)]
pub(super) struct Dependencies {
    pub edges: Vec<Dependency>,
    pub incomplete: BTreeSet<Issue>,
    pub violations: BTreeSet<Issue>,
    pub used: Externals,
}

#[derive(Default)]
pub(super) struct Externals {
    pub rust: BTreeSet<String>,
    pub python: BTreeSet<String>,
}

impl Dependencies {
    pub fn add(&mut self, other: Self) {
        let Self {
            edges,
            incomplete,
            violations,
            used,
        } = other;
        self.edges.extend(edges);
        self.incomplete.extend(incomplete);
        self.violations.extend(violations);
        self.used.rust.extend(used.rust);
        self.used.python.extend(used.python);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Sources<'a> {
    pub root: &'a Path,
    pub files: &'a BTreeSet<PathBuf>,
    pub scope: &'a BTreeSet<PathBuf>,
}

pub(super) fn incomplete(path: &Path, line: Option<usize>, reason: impl Display) -> Issue {
    Issue {
        path: path.into(),
        line,
        message: format!("dependency analysis incomplete: {reason:#}"),
    }
}
