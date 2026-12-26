use crate::project_memory::SCRATCH;
use crate::settings_model::paths::globs;
use crate::structural_lint::targeting::file_discovery;
use crate::structural_lint::targeting::inventory::{Inventory, directories};
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::{Directory, IgnoreRules, Repository};
use anyhow::{Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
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

pub(super) fn existing(root: &Path, skills: &str, added: Option<&str>) -> Result<Inventory> {
    let Some(root) = fs::present(fs::canonicalize(root))? else {
        return Ok(Inventory {
            files: Vec::new(),
            directories: BTreeMap::new(),
        });
    };
    let mut inventory = file_discovery::maintained_inventory(&root, &globs(&unread(skills))?)?;
    let visible = visible(&root, &inventory, added)?;
    inventory.files.retain(|path| visible.contains(path));
    inventory
        .directories
        .retain(|path, _| visible.contains(path));
    Ok(inventory)
}

pub fn ignore_rules(root: &Path) -> Result<IgnoreRules<'_>> {
    IgnoreRules::of(Directory {
        path: root,
        ignores_case: fs::ignores_case(root)?,
    })
}

// DECISION: D303
fn visible(root: &Path, inventory: &Inventory, added: Option<&str>) -> Result<BTreeSet<PathBuf>> {
    let tracked = tracked(root)?;
    let paths = inventory.files.iter().chain(inventory.directories.keys());
    let untracked = paths.filter(|path| !tracked.contains(*path)).cloned();
    let rules = ignore_rules(root)?;
    let mut shown = rules.unignored(untracked.collect())?;
    if let Some(name) = added {
        let parents = shown.iter().flat_map(|path| path.ancestors());
        let directories = parents.filter(|path| inventory.directories.contains_key(*path));
        let hidden = rules.hidden_by_root_line(name, &directories.collect())?;
        shown.retain(|path| !path.ancestors().any(|parent| hidden.contains(parent)));
    }
    Ok(shown.into_iter().chain(tracked).collect())
}

fn tracked(root: &Path) -> Result<BTreeSet<PathBuf>> {
    let Some(repository) = Repository::discover(root)? else {
        return Ok(BTreeSet::new());
    };
    let files = repository.staged_files()?;
    let paths = files.iter().flat_map(|file| Path::new(file).ancestors());
    Ok(paths.map(PathBuf::from).collect())
}

pub(super) fn ensure_stored(root: &Path, directory: &str) -> Result<()> {
    let path = fs::relative(root, directory)?;
    let mut names = path
        .strip_prefix(root)?
        .iter()
        .map(OsStr::to_ascii_lowercase);
    let cached = names.clone().next().is_some_and(|first| first == CACHE);
    let temporary = names.any(|name| name == SCRATCH);
    ensure!(
        !cached && !temporary,
        "init cannot use {directory}: it lies in {CACHE}/ or {SCRATCH}/, which Git does not store"
    );
    Ok(())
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
