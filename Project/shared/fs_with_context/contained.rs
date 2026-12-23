use super::symlinks::{Trace, resolve, trace};
use anyhow::{Context, Result, ensure};
use std::path::{Component, Path, PathBuf};

// DECISION: D254
pub fn rooted(root: &Path, value: &str) -> Option<PathBuf> {
    let resolved = resolve(&root.join(value)).ok()?;
    resolved.strip_prefix(root).ok().map(Path::to_owned)
}

pub fn granted(root: &Path, value: &str) -> Result<PathBuf> {
    if let Some(below) = value.strip_prefix("~/") {
        let home = std::env::home_dir().filter(|home| home.is_absolute());
        let home = home.context("no absolute home directory")?;
        return resolve(&home.join(below));
    }
    let named = Path::new(value);
    let outside = named.is_absolute();
    if outside {
        return resolve(named);
    }
    relative(root, value)
}

pub fn traced(root: &Path, value: &str) -> Result<Trace> {
    let Trace { links, file } = trace(&root.join(value))?;
    let inside = links.iter().filter(|link| link.starts_with(root));
    let file = file.strip_prefix(root);
    let file = file.with_context(|| format!("path escapes project: {value}"))?;
    Ok(Trace {
        links: inside
            .map(|link| link.trim_prefix(root).to_owned())
            .collect(),
        file: file.to_owned(),
    })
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
