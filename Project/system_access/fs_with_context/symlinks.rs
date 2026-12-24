use super::path_errors::{self, at};
use anyhow::{Result, bail};
use std::{
    fs::Metadata,
    path::{Component, Path, PathBuf},
};

pub fn symlink_metadata(path: impl AsRef<Path>) -> path_errors::Result<Metadata> {
    at("inspect", path.as_ref(), std::fs::symlink_metadata(&path))
}

pub fn read_link(path: impl AsRef<Path>) -> path_errors::Result<PathBuf> {
    at("read link", path.as_ref(), std::fs::read_link(&path))
}

pub fn canonicalize(path: impl AsRef<Path>) -> path_errors::Result<PathBuf> {
    at("resolve", path.as_ref(), std::fs::canonicalize(&path))
}

// DECISION: D199
pub fn resolve(path: &Path) -> Result<PathBuf> {
    let relative = !path.is_absolute();
    if relative {
        return Ok(trace(path)?.file);
    }
    match canonicalize(path) {
        Ok(existing) => Ok(existing),
        Err(_) => Ok(trace(path)?.file),
    }
}

pub struct Trace {
    pub links: Vec<PathBuf>,
    pub file: PathBuf,
}

pub(super) fn trace(path: &Path) -> Result<Trace> {
    let mut links = Vec::new();
    let file = resolve_limited(path, 0, &mut links)?;
    Ok(Trace { links, file })
}
fn resolve_limited(path: &Path, depth: u8, links: &mut Vec<PathBuf>) -> Result<PathBuf> {
    let cycle = depth > 32;
    if cycle {
        bail!("symlink cycle");
    }
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                result.pop();
            }
            Component::CurDir => {}
            other @ (Component::Prefix(_) | Component::RootDir | Component::Normal(_)) => {
                result.push(other.as_os_str());
            }
        }
        let symlink = symlink_metadata(&result).is_ok_and(|meta| meta.file_type().is_symlink());
        if symlink {
            let target = read_link(&result)?;
            links.push(result.clone());
            result.pop();
            result = resolve_limited(&result.join(target), depth + 1, links)?;
        } else {
            stored_name(&mut result);
        }
    }
    Ok(result)
}
// DECISION: D199
fn stored_name(path: &mut PathBuf) {
    let canonical = canonicalize(&*path);
    let stored = canonical
        .ok()
        .and_then(|found| found.file_name().map(|name| name.to_os_string()));
    if let Some(name) = stored {
        path.set_file_name(name);
    }
}
