use crate::project_memory::SCRATCH;
use crate::settings_model::paths::globs;
use crate::structural_lint::targeting::file_discovery;
use crate::structural_lint::targeting::inventory::{Inventory, directories};
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::Repository;
use anyhow::{Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    path::{Path, PathBuf},
};

// DECISION: D189
pub(super) const CACHE: &str = ".cache";
pub const IGNORE_FILE: &str = ".gitignore";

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

pub(super) fn existing(root: &Path, skills: &str, ignore: &[u8]) -> Result<Inventory> {
    let Some(root) = fs::present(fs::canonicalize(root))? else {
        return Ok(Inventory {
            files: Vec::new(),
            directories: BTreeMap::new(),
        });
    };
    let mut inventory = file_discovery::maintained_inventory(&root, &globs(&unread(skills))?)?;
    let visible = visible(&root, &inventory, ignore)?;
    inventory.files.retain(|path| visible.contains(path));
    inventory
        .directories
        .retain(|path, _| visible.contains(path));
    Ok(inventory)
}

// DECISION: D303
fn visible(root: &Path, inventory: &Inventory, ignore: &[u8]) -> Result<BTreeSet<PathBuf>> {
    let rules = tempfile::tempdir()?;
    let judge = Repository::new(rules.path());
    judge.run(&["init", "-q"])?;
    for directory in inventory.directories.keys() {
        let file = root.join(directory).join(IGNORE_FILE);
        let regular = fs::symlink_metadata(&file).is_ok_and(|found| found.is_file());
        if regular {
            let copy = rules.path().join(directory);
            fs::create_dir_all(&copy)?;
            fs::write(copy.join(IGNORE_FILE), fs::read(&file)?)?;
        }
    }
    fs::write(rules.path().join(IGNORE_FILE), ignore)?;
    let directories = inventory.directories.keys().map(|path| path.join(""));
    let paths = inventory.files.iter().cloned().chain(directories);
    let mut visible: BTreeSet<PathBuf> = judge.unignored(paths.collect())?.into_iter().collect();
    if let Some(repository) = Repository::discover(root)? {
        let tracked = repository.staged_files()?;
        visible.extend(tracked.into_iter().map(PathBuf::from));
    }
    Ok(visible)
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
