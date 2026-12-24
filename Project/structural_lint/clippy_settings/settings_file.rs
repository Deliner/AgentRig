// DECISION: D284
use super::thresholds::gaps;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result, bail, ensure};
use std::path::{Path, PathBuf};

const FILES: [&str; 2] = [".clippy.toml", "clippy.toml"];

pub fn holds_settings(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    name.is_some_and(|name| FILES.contains(&name))
}

#[derive(Clone, Copy)]
pub struct Search<'a> {
    pub root: &'a Path,
    pub directory: &'a Path,
}
impl Search<'_> {
    pub fn effective(self) -> Option<PathBuf> {
        self.directory
            .ancestors()
            .take_while(|ancestor| ancestor.starts_with(self.root))
            .flat_map(|ancestor| FILES.map(|name| ancestor.join(name)))
            .find(|path| path.is_file())
    }
    pub fn verified(self, packages: &[PathBuf]) -> Result<PathBuf> {
        let settings = self.effective().with_context(|| {
            format!(
                "no clippy.toml holds the AgentRig thresholds for {}",
                self.directory.display()
            )
        })?;
        let shown = settings.trim_prefix(self.root).display();
        let text = fs::read_to_string(&settings)?;
        let gaps = gaps(&text).with_context(|| format!("parse {shown}"))?;
        let gaps: Vec<String> = gaps.iter().map(|gap| format!("{gap}")).collect();
        ensure!(gaps.is_empty(), "{shown} has {}", gaps.join("; "));
        for directory in packages {
            let nearest = Search { directory, ..self }.effective();
            if let Some(other) = nearest.filter(|nearest| *nearest != settings) {
                bail!(
                    "{} replaces {shown} for a package of the workspace; keep the Clippy settings of all packages in {shown}",
                    other.trim_prefix(self.root).display()
                );
            }
        }
        let directory = settings
            .parent()
            .context("the Clippy settings lie in no directory")?;
        Ok(directory.to_path_buf())
    }
}
