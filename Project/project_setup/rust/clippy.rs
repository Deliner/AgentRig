use crate::structural_lint::clippy_settings::{Search, gaps};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};

#[derive(PartialEq)]
pub struct Settings {
    path: PathBuf,
    contents: String,
}

impl Settings {
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn write(&self) -> Result<()> {
        Ok(fs::write(&self.path, &self.contents)?)
    }
}

// DECISION: D284
pub fn settings(root: &Path, manifest: &str) -> Result<Settings> {
    let manifest = root.join(manifest);
    let directory = manifest
        .parent()
        .context("Cargo manifest has no directory")?;
    let search = Search { root, directory };
    let (path, existing) = match search.effective() {
        Some(path) => {
            let existing = fs::read_to_string(&path)?;
            (path, existing)
        }
        None => (root.join("clippy.toml"), String::new()),
    };
    let gaps = gaps(&existing).with_context(|| format!("parse {}", path.display()))?;
    let mut missing = String::new();
    for gap in gaps {
        ensure!(
            gap.found.is_none(),
            "init collision: {} has {gap}; existing files were preserved",
            path.display()
        );
        let (key, required) = (gap.key, gap.required);
        missing.push_str(&format!("{key} = {required}\n"));
    }
    Ok(Settings {
        contents: missing + &existing,
        path,
    })
}
