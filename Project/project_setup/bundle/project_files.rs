use crate::project_memory::SCRATCH;
use crate::settings_model::paths::globs;
use crate::structural_lint::targeting::file_discovery;
use crate::structural_lint::targeting::inventory::{Inventory, directories};
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::{Directory, IGNORE_FILE, IgnoreRules, Repository};
use anyhow::{Result, ensure};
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

// DECISION: D303
pub(super) fn existing(root: &Path, skills: &str, added: Option<&str>) -> Result<Inventory> {
    let Some(root) = fs::present(fs::canonicalize(root))? else {
        return Ok(Inventory {
            files: Vec::new(),
            directories: BTreeMap::new(),
        });
    };
    let rules = ignore_rules(&root)?.with_root_line(added);
    let exclude = globs(&unread(skills))?;
    file_discovery::versioned_inventory(&rules, &root, &exclude)
}

pub fn ignore_rules(root: &Path) -> Result<IgnoreRules<'_>> {
    if let Some(repository) = Repository::discover(root)? {
        return Ok(repository.ignore_rules());
    }
    IgnoreRules::without_repository(Directory {
        path: root,
        ignores_case: fs::ignores_case(root)?,
    })
}

pub(super) fn ensure_stored(root: &Path, directory: &str) -> Result<()> {
    let path = fs::relative(root, directory)?;
    let mut names = path
        .strip_prefix(root)?
        .iter()
        .map(OsStr::to_ascii_lowercase);
    let first = names.clone().next().unwrap_or_default();
    ensure!(
        first != IGNORE_FILE,
        "init cannot use {directory}: {IGNORE_FILE} is the file that names what Git ignores"
    );
    let cached = first == CACHE;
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
