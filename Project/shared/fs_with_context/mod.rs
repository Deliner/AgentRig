// DECISION: D106
mod contained;
mod modification_time;
mod path_errors;
mod symlinks;
#[cfg(test)]
mod tests;

use path_errors::at;
use std::{
    ffi::OsStr,
    fs::{DirEntry, Metadata, TryLockError},
    io::{BufRead, BufReader, Read},
    path::Path,
};

pub use contained::{granted, relative, rooted, traced};
pub use modification_time::{Modified, set_modified};
pub use path_errors::{Error, Result, file, present};
pub use std::fs::{File, OpenOptions, Permissions};
pub use std::os::unix::fs::PermissionsExt;
pub use symlinks::{Trace, canonicalize, read_link, resolve, symlink_metadata};

pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    at("read", path.as_ref(), std::fs::read(&path))
}

pub fn read_to_string(path: impl AsRef<Path>) -> Result<String> {
    at("read", path.as_ref(), std::fs::read_to_string(&path))
}

pub fn first_line(path: impl AsRef<Path>, limit: u64) -> Result<Vec<u8>> {
    let mut line = Vec::new();
    let mut start = BufReader::new(open(&path)?.take(limit));
    at("read", path.as_ref(), start.read_until(b'\n', &mut line))?;
    Ok(line)
}

pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> Result<()> {
    at("write", path.as_ref(), std::fs::write(&path, contents))
}

pub fn open(path: impl AsRef<Path>) -> Result<File> {
    at("open", path.as_ref(), File::open(&path))
}

pub fn open_with(options: &OpenOptions, path: impl AsRef<Path>) -> Result<File> {
    at("open", path.as_ref(), options.open(&path))
}

pub fn lock(path: impl AsRef<Path>) -> Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).write(true);
    let file = open_with(&options, &path)?;
    at("lock", path.as_ref(), file.lock())?;
    Ok(file)
}

pub fn try_lock(path: impl AsRef<Path>) -> Result<Option<File>> {
    let file = open(&path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => at("lock", path.as_ref(), Err(error)),
    }
}

pub struct Move<'a> {
    pub from: &'a Path,
    pub to: &'a Path,
}

pub fn rename(paths: Move<'_>) -> Result<()> {
    at("move", paths.from, std::fs::rename(paths.from, paths.to))
}

pub fn create_dir_all(path: impl AsRef<Path>) -> Result<()> {
    at(
        "create directory",
        path.as_ref(),
        std::fs::create_dir_all(&path),
    )
}

pub fn read_dir(path: impl AsRef<Path>) -> Result<impl Iterator<Item = Result<DirEntry>>> {
    let directory = path.as_ref().to_path_buf();
    let entries = at("read directory", &directory, std::fs::read_dir(&directory))?;
    Ok(entries.map(move |entry| at("read directory", &directory, entry)))
}

pub fn metadata(path: impl AsRef<Path>) -> Result<Metadata> {
    at("inspect", path.as_ref(), std::fs::metadata(&path))
}

pub fn file_metadata(file: &File, path: impl AsRef<Path>) -> Result<Metadata> {
    at("inspect", path.as_ref(), file.metadata())
}

pub fn try_exists(path: impl AsRef<Path>) -> Result<bool> {
    at("inspect", path.as_ref(), path.as_ref().try_exists())
}

pub fn set_permissions(path: impl AsRef<Path>, permissions: Permissions) -> Result<()> {
    at(
        "set permissions on",
        path.as_ref(),
        std::fs::set_permissions(&path, permissions),
    )
}

pub fn symlink(target: &OsStr, link: impl AsRef<Path>) -> Result<()> {
    at(
        "link",
        link.as_ref(),
        std::os::unix::fs::symlink(target, &link),
    )
}

pub fn remove_file(path: impl AsRef<Path>) -> Result<()> {
    at("remove", path.as_ref(), std::fs::remove_file(&path))
}

pub fn remove_dir(path: impl AsRef<Path>) -> Result<()> {
    at("remove", path.as_ref(), std::fs::remove_dir(&path))
}

pub fn remove_dir_all(path: impl AsRef<Path>) -> Result<()> {
    // DECISION: D106 recursive-deletion
    at("remove", path.as_ref(), std::fs::remove_dir_all(&path))
}
