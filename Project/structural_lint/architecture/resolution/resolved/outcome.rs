use std::{collections::BTreeSet, path::PathBuf};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Resolved {
    pub files: BTreeSet<PathBuf>,
    // DECISION: D227
    pub initializers: BTreeSet<PathBuf>,
    pub external: BTreeSet<String>,
    // DECISION: D105
    pub brought: BTreeSet<String>,
}

impl Resolved {
    pub fn extend(&mut self, other: Self) {
        self.files.extend(other.files);
        self.initializers.extend(other.initializers);
        self.external.extend(other.external);
        self.brought.extend(other.brought);
    }
}
