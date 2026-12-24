use anyhow::{Result, bail};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::path::{Path, PathBuf};

const EXPANDING: [char; 7] = ['*', '?', '[', ']', '{', '\\', '$'];
// DECISION: D196
// DECISION: D213
pub fn literal(pattern: &str) -> PathBuf {
    let home = pattern.starts_with('~');
    Path::new(pattern)
        .components()
        .take_while(|part| !home && !part.as_os_str().to_string_lossy().contains(EXPANDING))
        .collect()
}

pub fn globs(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let empty = pattern.trim().is_empty();
        if empty {
            bail!("empty glob");
        }
        let escapes_root =
            Path::new(pattern).is_absolute() || pattern.split('/').any(|part| part == "..");
        if escapes_root {
            bail!("globs must stay relative to the repository: {pattern}");
        }
        reject_unmatchable(pattern)?;
        builder.add(GlobBuilder::new(pattern).literal_separator(true).build()?);
    }
    Ok(builder.build()?)
}

fn reject_unmatchable(pattern: &str) -> Result<()> {
    let parts: Vec<&str> = pattern
        .trim()
        .split('/')
        .filter(|part| !["", "."].contains(part))
        .collect();
    let root = parts.is_empty();
    let correct = if root {
        ".".to_owned()
    } else {
        parts.join("/")
    };
    let matchable = pattern == correct;
    if matchable {
        return Ok(());
    }
    let directory = !root && pattern.trim_end().ends_with('/');
    if directory {
        bail!(
            "glob '{pattern}' matches no path; write '{correct}' for the directory itself or '{correct}/**' for the paths inside it"
        );
    }
    bail!("glob '{pattern}' matches no path; write '{correct}'")
}
