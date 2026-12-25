// DECISION: D213
use super::config::{Config, FILE, PROJECT_SKILLS, Paths, module, service};
use super::mode::Mode;
use anyhow::{Context as _, Result};
use std::path::{Path, PathBuf};

const FIXED: [&str; 2] = ["justfile", ".agentrig/just"];
const MODULES: [&str; 6] = ["git", "commands", "checks", "hooks", "tools", "rust"];
// DECISION: D292
const SERVICE: [&str; 3] = ["bin", "hooks", "mods"];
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
const PERSONAL: &str = ".claude/settings.local.json";

fn records(settings: &Paths) -> String {
    format!("{}/{RECORDS}", settings.runtime)
}

fn services(settings: &Paths) -> [String; 3] {
    SERVICE.map(|name| settings.service_path(name))
}

fn directories(settings: &Paths) -> Vec<String> {
    let mut directories = vec![".git".to_owned(), records(settings), FIXED[1].to_owned()];
    directories.extend(services(settings));
    directories
}

// DECISION: D246
// DECISION: D276
pub fn kept_values(settings: &Paths) -> Vec<String> {
    let mut kept = vec![".git".to_owned(), records(settings)];
    kept.extend(STANDARDS.map(String::from));
    kept.push(PERSONAL.to_owned());
    kept.push(format!("{}/NorthStar.md", settings.memory));
    kept.push(settings.service_path("hooks"));
    kept.push(module("hooks"));
    kept
}

pub fn enforced_values(settings: &Paths) -> Vec<String> {
    let mut enforced: Vec<String> = FIXED.map(String::from).into();
    enforced.extend(configuration());
    enforced.extend(services(settings));
    enforced.extend(own_skills(settings));
    enforced.extend(kept_values(settings));
    enforced
}

// DECISION: D276
pub fn fixed_values() -> Vec<String> {
    let mut fixed = vec![".git".to_owned(), PERSONAL.to_owned()];
    fixed.extend(FIXED.into_iter().chain(STANDARDS).map(String::from));
    fixed.extend(configuration());
    let directory = service();
    fixed.extend(SERVICE.map(|name| format!("{directory}/{name}")));
    fixed.push(format!("{directory}/{PROJECT_SKILLS}"));
    fixed
}

// DECISION: D298
// DECISION: D300
fn own_skills(settings: &Paths) -> Vec<String> {
    vec![settings.project_skills()]
}

fn configuration() -> Vec<String> {
    std::iter::once(FILE.to_owned())
        .chain(MODULES.map(module))
        .collect()
}

// DECISION: D288
#[derive(Clone, Copy)]
pub enum Kind {
    Directory,
    File,
    Optional,
}

// DECISION: D288
pub struct Closed<'a> {
    pub path: &'a Path,
    pub kind: Kind,
}

pub struct Protection {
    paths: Vec<PathBuf>,
    kept: Vec<PathBuf>,
    directories: Vec<PathBuf>,
    optional: Vec<PathBuf>,
    pin: Option<PathBuf>,
    lint: Vec<PathBuf>,
    absent: Vec<PathBuf>,
}
pub struct Located {
    pub links: Vec<PathBuf>,
    pub file: PathBuf,
}
impl Located {
    pub fn paths(self) -> impl Iterator<Item = PathBuf> {
        self.links.into_iter().chain([self.file])
    }
}
// DECISION: D280
pub struct Named {
    pub located: Located,
    pub absent: bool,
}
pub struct Enforcement<'a> {
    pub config: &'a Config,
    pub committed: &'a Paths,
    pub hook_files: Vec<Named>,
}
impl Protection {
    pub fn of(
        enforcement: Enforcement<'_>,
        trace: impl Fn(&str) -> Result<Located>,
    ) -> Result<Self> {
        let Enforcement {
            config,
            committed,
            hook_files,
        } = enforcement;
        let both =
            |values: fn(&Paths) -> Vec<String>| [values(&config.paths), values(committed)].concat();
        let traced = |values: Vec<String>| all(&values, &trace);
        let mut kept = traced(kept_values(&config.paths))?;
        let mut optional = traced(kept_values(committed))?;
        optional.retain(|path| !kept.contains(path));
        optional.extend(traced(vec![PERSONAL.to_owned()])?);
        kept.extend(optional.iter().cloned());
        optional.extend(traced(both(own_skills))?);
        let absent = unwritten(&hook_files);
        kept.extend(hook_files.into_iter().flat_map(|file| file.located.paths()));
        let mut paths = traced(both(enforced_values))?;
        paths.extend(kept.iter().cloned());
        paths.extend(all(&config.hooks.protected, &trace).context("hooks.protected")?);
        let pin = config.git.pin.as_deref().map(&trace).transpose();
        let pin = pin.context("git.pin")?;
        let pinned = pin.as_ref().map(|pin| pin.file.clone());
        paths.extend(pin.into_iter().flat_map(Located::paths));
        let lint = traced(both(|paths| vec![paths.lint.clone()]));
        let lint = distinct(lint.context("paths.lint")?);
        paths.extend(lint.iter().cloned());
        Ok(Self {
            paths: distinct(paths),
            kept: distinct(kept),
            directories: traced(both(directories))?,
            optional,
            pin: pinned,
            lint,
            absent,
        })
    }
    pub fn pin(&self) -> Option<&Path> {
        self.pin.as_deref()
    }
    pub fn lint(&self) -> &[PathBuf] {
        &self.lint
    }
    // DECISION: D261
    pub fn holds_lint(&self, path: &Path) -> bool {
        self.lint.iter().any(|lint| lint == path)
    }
    // DECISION: D246
    pub fn closed_to_agents(&self, path: &Path, mode: Mode) -> bool {
        let kept = reaches(&self.kept, path);
        match mode {
            Mode::Master => kept,
            Mode::Slave => {
                let enforced = self.touched(path) && !self.holds_lint(path);
                kept || enforced
            }
        }
    }
    // DECISION: D288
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
            return Kind::Directory;
        }
        let optional = self.optional.contains(path);
        if optional { Kind::Optional } else { Kind::File }
    }
    // DECISION: D246
    // DECISION: D261
    pub fn awaits_approval(&self, path: &Path, mode: Mode) -> bool {
        match mode {
            Mode::Master => reaches(&self.kept, path) || reaches(&self.lint, path),
            Mode::Slave => self.touched(path),
        }
    }
    pub fn touched(&self, path: &Path) -> bool {
        reaches(&self.paths, path)
    }
}
fn all(values: &[String], trace: &impl Fn(&str) -> Result<Located>) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for value in values {
        paths.extend(trace(value)?.paths());
    }
    Ok(paths)
}
fn distinct(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort();
    paths.dedup();
    paths
}
// DECISION: D280
fn unwritten(files: &[Named]) -> Vec<PathBuf> {
    let absent = files.iter().filter(|file| file.absent);
    absent.map(|file| file.located.file.clone()).collect()
}
fn reaches(protected: &[PathBuf], path: &Path) -> bool {
    protected
        .iter()
        .any(|protected| path.starts_with(protected) || protected.starts_with(path))
}
