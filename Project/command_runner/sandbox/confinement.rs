use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

// DECISION: D203
// DECISION: D288
// DECISION: D254
pub enum Confinement<'a> {
    Reading,
    Writing {
        denied: &'a [PathBuf],
    },
    Barring {
        project: &'a Path,
        denied: &'a [PathBuf],
    },
    Listed(Listed<'a>),
}
pub struct Listed<'a> {
    pub writable: Vec<PathBuf>,
    pub network: Network,
    pub project: &'a Path,
    pub denied: &'a [PathBuf],
}
#[derive(Clone, Copy)]
pub enum Network {
    Cut,
    Open,
}
// DECISION: D288
pub fn ancestors<'a>(root: &Path, denied: &'a [PathBuf]) -> BTreeSet<&'a Path> {
    denied
        .iter()
        .flat_map(|path| path.ancestors().skip(1))
        .filter(|ancestor| *ancestor != root && ancestor.starts_with(root))
        .collect()
}
// DECISION: D254
pub fn standing(project: &Path) -> Vec<&Path> {
    let below_the_system_root = project.ancestors().filter(|path| path.parent().is_some());
    let mut standing: Vec<&Path> = below_the_system_root.collect();
    standing.reverse();
    standing
}
