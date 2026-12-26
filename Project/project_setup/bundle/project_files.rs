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
use tempfile::TempDir;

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
    let planned = planned_ignore_files(root, inventory, ignore)?;
    let paths = inventory.files.iter().chain(inventory.directories.keys());
    let paths: Vec<PathBuf> = paths.cloned().collect();
    let Some(repository) = Repository::discover(root)? else {
        let blank = Repository::new(planned.path());
        blank.run(&["init", "-q"])?;
        return Ok(blank.unignored(paths)?.into_iter().collect());
    };
    let shown = repository.unignored_in(planned.path(), paths)?;
    let tracked = repository.staged_files()?;
    let tracked = tracked
        .iter()
        .flat_map(|file| Path::new(file).ancestors())
        .map(PathBuf::from);
    Ok(shown.into_iter().chain(tracked).collect())
}

fn planned_ignore_files(root: &Path, inventory: &Inventory, ignore: &[u8]) -> Result<TempDir> {
    let planned = tempfile::tempdir_in(root)?;
    for directory in inventory.directories.keys() {
        let copy = planned.path().join(directory);
        fs::create_dir_all(&copy)?;
        let file = root.join(directory).join(IGNORE_FILE);
        let regular = fs::symlink_metadata(&file).is_ok_and(|found| found.is_file());
        if regular {
            fs::write(copy.join(IGNORE_FILE), fs::read(&file)?)?;
        }
    }
    fs::write(planned.path().join(IGNORE_FILE), ignore)?;
    Ok(planned)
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
