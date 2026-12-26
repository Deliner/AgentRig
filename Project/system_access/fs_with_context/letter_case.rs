use super::file_operations::read_dir;
use super::path_errors::{Result, present};
use super::symlinks::symlink_metadata;
use std::{
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub fn ignores_case(directory: &Path) -> Result<bool> {
    let entries = read_dir(directory)?.collect::<Result<Vec<_>>>()?;
    let entries = entries.iter().map(|entry| entry.path());
    let mut known = entries.chain(named_on_its_disk(directory)?);
    let Some((other, path)) = known.find_map(|path| Some((in_other_case(&path)?, path))) else {
        return Ok(false);
    };
    let found = symlink_metadata(path)?.ino();
    let other = present(symlink_metadata(other))?;
    Ok(other.is_some_and(|other| other.ino() == found))
}

fn named_on_its_disk(directory: &Path) -> Result<Vec<PathBuf>> {
    let disk = symlink_metadata(directory)?.dev();
    let mut named = Vec::new();
    for path in directory.ancestors() {
        let Some(parent) = path.parent() else {
            break;
        };
        let mounted = symlink_metadata(parent)?.dev() != disk;
        if mounted {
            break;
        }
        named.push(path.to_path_buf());
    }
    Ok(named)
}

fn in_other_case(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?;
    let cases = [name.to_ascii_uppercase(), name.to_ascii_lowercase()];
    let other = cases.into_iter().find(|other| other != name)?;
    Some(path.with_file_name(other))
}
