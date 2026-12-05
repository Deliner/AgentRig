use crate::shared::fs_with_context::{self as fs, Permissions, PermissionsExt};
use crate::shared::vcs::{Entry, FileKind, Repository, validate_entry_path};
use anyhow::{Context, Result, bail};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

struct Exported {
    path: PathBuf,
    mode: Option<u32>,
    object: String,
}

pub fn export_revision(repository: &Repository<'_>, reference: &str) -> Result<tempfile::TempDir> {
    let revision = repository.resolve(reference)?;
    let directory = tempfile::tempdir()?;
    let files = planned(repository.tree(&revision)?, directory.path())?;
    let objects: Vec<&str> = files.iter().map(|file| file.object.as_str()).collect();
    let mut pending = files.iter();
    let mut links_after_contents = Vec::new();
    repository.blobs(&objects, |bytes| {
        let file = pending
            .next()
            .context("Git returned an unrequested object")?;
        match file.mode {
            Some(mode) => {
                fs::write(&file.path, bytes)?;
                fs::set_permissions(&file.path, Permissions::from_mode(mode))?;
            }
            None => links_after_contents.push((file.path.clone(), bytes)),
        }
        Ok(())
    })?;
    for (path, target) in links_after_contents {
        fs::symlink(OsStr::from_bytes(&target), path)?;
    }
    Ok(directory)
}

fn planned(entries: BTreeMap<String, Entry>, directory: &Path) -> Result<Vec<Exported>> {
    let mut files = Vec::new();
    for (name, entry) in entries {
        validate_entry_path(&name)?;
        let mode = match entry.kind {
            FileKind::Submodule => bail!(
                "revision export cannot include submodule {name}; export its repository separately"
            ),
            FileKind::Symlink => None,
            FileKind::Executable => Some(0o755),
            FileKind::File => Some(0o644),
        };
        let path = directory.join(&name);
        let parent = path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("exported path has no parent"))?;
        fs::create_dir_all(parent)?;
        let object = entry.object;
        files.push(Exported { path, mode, object });
    }
    Ok(files)
}
