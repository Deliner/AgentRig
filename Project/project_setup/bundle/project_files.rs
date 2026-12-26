use crate::project_memory::SCRATCH;
use crate::settings_model::paths::globs;
use crate::structural_lint::targeting::file_discovery;
use crate::structural_lint::targeting::inventory::{Inventory, directories};
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::newly_hidden;
use anyhow::Result;
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    path::{Path, PathBuf},
};

// DECISION: D189
pub(super) const CACHE: &str = ".cache";

pub(super) fn unread(skills: &str) -> Vec<String> {
    [
        ".git",
        CACHE,
        "**/__pycache__",
        "**/.venv",
        "**/target",
        skills,
    ]
    .into_iter()
    .flat_map(|path| [path.to_owned(), format!("{path}/**")])
    .collect()
}

pub(super) fn existing(root: &Path, skills: &str) -> Result<Inventory> {
    let Some(root) = fs::present(fs::canonicalize(root))? else {
        return Ok(Inventory {
            files: Vec::new(),
            directories: BTreeMap::new(),
        });
    };
    let mut inventory = file_discovery::maintained_inventory(&root, &globs(&unread(skills))?)?;
    let hidden = newly_hidden(&root, &scratch_rule())?;
    let visible = |path: &Path| !hidden.iter().any(|name| path.starts_with(name));
    inventory.files.retain(|path| visible(path));
    inventory.directories.retain(|path, _| visible(path));
    Ok(inventory)
}

// DECISION: D303
pub fn scratch_rule() -> String {
    format!("{SCRATCH}/")
}

pub(super) fn stored(path: &Path) -> bool {
    let mut names = path.iter().map(OsStr::to_ascii_lowercase);
    let cached = names.clone().next().is_some_and(|first| first == CACHE);
    let temporary = names.any(|name| name == SCRATCH);
    !cached && !temporary
}

pub(super) fn installed(
    existing: &Inventory,
    files: Vec<PathBuf>,
    exclude: &[String],
) -> Result<Inventory> {
    let exclude = globs(exclude)?;
    let added = files.into_iter().filter(|path| !exclude.is_match(path));
    let files: Vec<PathBuf> = existing.files.iter().cloned().chain(added).collect();
    let mut directories = directories(&files);
    directories.extend(existing.directories.clone());
    Ok(Inventory { files, directories })
}
