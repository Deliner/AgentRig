use super::dependencies::Externals;
use super::scope::Scope;
use crate::structural_lint::architecture::contract_rules::Issue;
use crate::structural_lint::rule_identities::{PYTHON_SEED, RUST_SEED, Settings};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

// DECISION: D141
pub(super) fn unused_externals(
    settings: &Settings,
    scope: &Scope,
    used: Option<&Externals>,
) -> Vec<Issue> {
    let Some(used) = used else {
        return Vec::new();
    };
    let searched = format!(
        "{count} files this rule reads under {root}",
        count = scope.files.len(),
        root = common_root(&scope.directories).display()
    );
    let rust = settings
        .external
        .rust
        .iter()
        .filter(|name| !RUST_SEED.contains(&name.as_str()) && !used.rust.contains(*name))
        .map(|name| format!("Rust dependency {name}"));
    let python = settings
        .external
        .python
        .iter()
        .filter(|name| !PYTHON_SEED.contains(&name.as_str()) && !used.python.contains(*name))
        .map(|name| format!("Python dependency {name}"));
    unused(Path::new("."), &searched, rust.chain(python))
}

fn unused(owner: &Path, searched: &str, dependencies: impl Iterator<Item = String>) -> Vec<Issue> {
    dependencies
        .map(|dependency| Issue {
            path: owner.into(),
            line: None,
            message: format!(
                "declared external {dependency} is not named in the analyzed code of the {searched}; \
                 add the file that uses it to this rule's selection, or remove the declaration"
            ),
        })
        .collect()
}

fn common_root(directories: &BTreeSet<PathBuf>) -> PathBuf {
    let mut paths = directories.iter();
    let first = paths.next().cloned().unwrap_or_default();
    let common = paths.fold(first, |common, path| {
        let shared = common
            .ancestors()
            .find(|ancestor| path.starts_with(ancestor));
        shared.map(Path::to_path_buf).unwrap_or_default()
    });
    let top = common.as_os_str().is_empty();
    if top { PathBuf::from(".") } else { common }
}
