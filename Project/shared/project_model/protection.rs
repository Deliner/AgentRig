// DECISION: D213
use super::config::{Config, FILE, Paths, module};
use super::mode::Mode;
use anyhow::{Context as _, Result};
use std::path::{Path, PathBuf};

const FIXED: [&str; 2] = ["justfile", ".agentrig/just"];
// DECISION: D214
const MODULES: [&str; 6] = ["git", "commands", "checks", "hooks", "tools", "rust"];
// DECISION: D231
const SERVICE: [&str; 3] = ["bin", "hooks", "mods"];
// DECISION: D226
// DECISION: D230
// DECISION: D253
pub const RECORDS: &str = "records";
// DECISION: D246
const STANDARDS: [&str; 6] = [
    "CLAUDE.md",
    "AGENTS.md",
    ".claude/settings.json",
    ".codex/hooks.json",
    ".codex/config.toml",
    ".agentrig/just/mode.just",
];

fn records(settings: &Paths) -> String {
    format!("{}/{RECORDS}", settings.runtime)
}

// DECISION: D246
// DECISION: D276
pub fn kept_values(settings: &Paths) -> Vec<String> {
    let mut kept = vec![".git".to_owned(), records(settings)];
    kept.extend(STANDARDS.map(String::from));
    kept.push(format!("{}/NorthStar.md", settings.memory));
    kept.push(settings.service_path("hooks"));
    kept.push(module("hooks"));
    kept
}

pub fn configuration() -> Vec<String> {
    std::iter::once(FILE.to_owned())
        .chain(MODULES.map(module))
        .collect()
}

// DECISION: D252
#[derive(Clone, Copy)]
pub enum Kind {
    Directory,
    File,
}

// DECISION: D252
pub struct Closed<'a> {
    pub path: &'a Path,
    pub kind: Kind,
}

pub struct Protection {
    paths: Vec<PathBuf>,
    kept: Vec<PathBuf>,
    directories: Vec<PathBuf>,
    pin: Option<PathBuf>,
    lint: PathBuf,
    absent: Vec<PathBuf>,
}
// DECISION: D280
pub struct Named {
    pub path: PathBuf,
    pub absent: bool,
}
impl Protection {
    pub fn of(
        config: &Config,
        hook_files: Vec<Named>,
        resolve: impl Fn(&str) -> Result<PathBuf>,
    ) -> Result<Self> {
        let settings = &config.paths;
        let mut directories = vec![".git".to_owned(), records(settings), FIXED[1].to_owned()];
        directories.extend(SERVICE.map(|name| settings.service_path(name)));
        let kept = kept_values(settings);
        let mut named: Vec<String> = FIXED.map(String::from).into();
        named.extend(configuration());
        named.extend(SERVICE.map(|name| settings.service_path(name)));
        let rooted = |values: &[String]| {
            values
                .iter()
                .map(|value| resolve(value))
                .collect::<Result<Vec<_>>>()
        };
        let mut kept = rooted(&kept)?;
        let absent = unwritten(&hook_files);
        kept.extend(hook_files.into_iter().map(|file| file.path));
        let mut paths = rooted(&named)?;
        paths.extend(kept.iter().cloned());
        for value in &config.hooks.protected {
            paths.push(resolve(value).context("hooks.protected")?);
        }
        let pin = pinned(config, &resolve)?;
        paths.extend(pin.clone());
        // DECISION: D214
        let lint = resolve(&settings.lint).context("paths.lint")?;
        paths.push(lint.clone());
        Ok(Self {
            paths,
            kept,
            directories: rooted(&directories)?,
            pin,
            lint,
            absent,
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
    // DECISION: D252
    pub fn closed(&self, mode: Mode) -> impl Iterator<Item = Closed<'_>> {
        let listed = match mode {
            Mode::Master => &self.kept,
            Mode::Slave => &self.paths,
        };
        listed
            .iter()
            .filter(move |path| self.closed_to_agents(path, mode) && !self.absent.contains(path))
            .map(|path| Closed {
                path,
                kind: self.kind(path),
            })
    }
    fn kind(&self, path: &PathBuf) -> Kind {
        let directory = self.directories.contains(path);
        if directory {
            Kind::Directory
        } else {
            Kind::File
        }
    }
    // DECISION: D246
    // DECISION: D261
    pub fn awaits_approval(&self, path: &Path, mode: Mode) -> bool {
        match mode {
            Mode::Master => reaches(&self.kept, path) || path == self.lint,
            Mode::Slave => self.touched(path),
        }
    }
    pub fn touched(&self, path: &Path) -> bool {
        reaches(&self.paths, path)
    }
}
fn pinned(config: &Config, resolve: &impl Fn(&str) -> Result<PathBuf>) -> Result<Option<PathBuf>> {
    let pin = config.git.pin.as_deref();
    pin.map(|pin| resolve(pin).context("git.pin")).transpose()
}
// DECISION: D280
fn unwritten(files: &[Named]) -> Vec<PathBuf> {
    let absent = files.iter().filter(|file| file.absent);
    absent.map(|file| file.path.clone()).collect()
}
fn reaches(protected: &[PathBuf], path: &Path) -> bool {
    protected
        .iter()
        .any(|protected| path.starts_with(protected) || protected.starts_with(path))
}
