// DECISION: D213
use super::mode::{self, Mode};
use super::settings_schema::{Config, FILE, module, relative};
use anyhow::{Context as _, Result};
use std::path::{Path, PathBuf};

const FIXED: [&str; 2] = ["justfile", ".agentrig/just"];
// DECISION: D214
const MODULES: [&str; 6] = ["git", "commands", "checks", "hooks", "tools", "rust"];
// DECISION: D231
const SERVICE: [&str; 3] = ["bin", "hooks", "mods"];
// DECISION: D226
// DECISION: D230
const RUNTIME: [&str; 4] = ["reminders", "approved", mode::RECORD, "compaction"];
// DECISION: D246
const STANDARDS: [&str; 6] = [
    "CLAUDE.md",
    "AGENTS.md",
    ".claude/settings.json",
    ".codex/hooks.json",
    ".codex/config.toml",
    ".agentrig/just/mode.just",
];

pub fn configuration() -> Vec<String> {
    std::iter::once(FILE.to_owned())
        .chain(MODULES.map(module))
        .collect()
}

pub struct Protection {
    paths: Vec<PathBuf>,
    kept: Vec<PathBuf>,
    pin: Option<PathBuf>,
    lint: PathBuf,
}
impl Protection {
    pub(super) fn of(root: &Path, config: &Config) -> Result<Self> {
        let settings = &config.paths;
        // DECISION: D246
        let mut standards: Vec<String> = STANDARDS.map(String::from).into();
        standards.push(format!("{}/NorthStar.md", settings.memory));
        standards.push(settings.service_path("hooks"));
        standards.push(module("hooks"));
        let mut kept = vec![".git".to_owned()];
        kept.extend(RUNTIME.map(|name| format!("{}/{name}", settings.runtime)));
        kept.extend(standards);
        let mut named: Vec<String> = FIXED.map(String::from).into();
        named.extend(configuration());
        named.extend(SERVICE.map(|name| settings.service_path(name)));
        let kept = rooted(root, &kept)?;
        let mut paths = rooted(root, &named)?;
        paths.extend(kept.iter().cloned());
        for value in &config.hooks.protected {
            paths.push(inside(root, value).context("hooks.protected")?);
        }
        let pin = config
            .git
            .pin
            .as_deref()
            .map(|pin| inside(root, pin).context("git.pin"))
            .transpose()?;
        paths.extend(pin.clone());
        // DECISION: D214
        let lint = inside(root, &settings.lint).context("paths.lint")?;
        paths.push(lint.clone());
        Ok(Self {
            paths,
            kept,
            pin,
            lint,
        })
    }
    pub fn pin(&self) -> Option<&Path> {
        self.pin.as_deref()
    }
    // DECISION: D226
    pub fn lint(&self) -> &Path {
        &self.lint
    }
    // DECISION: D226
    // DECISION: D246
    pub fn closed_to_agents(&self, path: &Path, mode: Mode) -> bool {
        match mode {
            Mode::Master => reaches(&self.kept, path),
            Mode::Slave => path != self.lint && self.touched(path),
        }
    }
    // DECISION: D246
    pub fn awaits_approval(&self, path: &Path, mode: Mode) -> bool {
        match mode {
            Mode::Master => reaches(&self.kept, path),
            Mode::Slave => self.touched(path),
        }
    }
    pub fn touched(&self, path: &Path) -> bool {
        reaches(&self.paths, path)
    }
}
fn reaches(protected: &[PathBuf], path: &Path) -> bool {
    protected
        .iter()
        .any(|protected| path.starts_with(protected) || protected.starts_with(path))
}
fn rooted(root: &Path, values: &[String]) -> Result<Vec<PathBuf>> {
    values.iter().map(|value| inside(root, value)).collect()
}
fn inside(root: &Path, value: &str) -> Result<PathBuf> {
    Ok(relative(root, value)?.strip_prefix(root)?.to_owned())
}
