use super::symlinks::resolve;
use anyhow::{Result, ensure};
use std::path::{Component, Path, PathBuf};

// DECISION: D254
pub fn rooted(root: &Path, value: &str) -> Option<PathBuf> {
    let resolved = resolve(&root.join(value)).ok()?;
    resolved.strip_prefix(root).ok().map(Path::to_owned)
}

pub fn relative(root: &Path, value: &str) -> Result<PathBuf> {
    let path = Path::new(value);
    ensure!(
        !value.is_empty()
            && !path.is_absolute()
            && !path.components().any(|c| matches!(c, Component::ParentDir)),
        "path must stay relative to project: {value}"
    );
    let resolved = resolve(&root.join(path))?;
    ensure!(resolved.starts_with(root), "path escapes project: {value}");
    Ok(resolved)
}
