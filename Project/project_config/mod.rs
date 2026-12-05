mod mode;
mod protection;
mod settings_schema;
#[cfg(test)]
mod tests;
use crate::shared::calling_agent::{Agent, Caller};
use anyhow::Result;
pub use mode::Mode;
pub use protection::{Protection, configuration as protected_configuration};
pub use settings_schema::{
    Access, AffectedTests, Area, Arguments, Capabilities, Check, CheckKind, Command, Config, FILE,
    Flag, Git, Hooks, Key, Kind, Lifetime, Oracle, Paths, Program, Removed, Route, RouteEvent,
    Runner, Rust, Tools, VERSION, View, Views, files, module, read, relative, sources,
};
use std::path::{Path, PathBuf};

pub struct Context {
    pub root: PathBuf,
    pub config: Config,
    pub runtime: PathBuf,
    pub cargo_target: Option<PathBuf>,
    pub caller: Caller,
    pub protection: Protection,
}
impl Context {
    pub fn load(root: &Path) -> Result<Self> {
        let root = settings_schema::project_root(root)?;
        let config = read(&root)?;
        config.validate(&root)?;
        let runtime = relative(&root, &config.paths.runtime)?;
        let protection = Protection::of(&root, &config)?;
        let caller = Caller {
            root: root.clone(),
            skills: config.paths.skills.clone().into(),
            agent: Agent::calling(),
        };
        Ok(Self {
            root,
            config,
            runtime,
            cargo_target: None,
            caller,
            protection,
        })
    }
    pub fn path(&self, value: &str) -> Result<PathBuf> {
        relative(&self.root, value)
    }
    // DECISION: D254
    pub fn rooted(&self, value: &str) -> Option<PathBuf> {
        settings_schema::rooted(&self.root, value)
    }
    pub fn manifest(&self) -> Result<Option<PathBuf>> {
        let manifest = self.config.rust.manifest.as_deref();
        manifest.map(|path| self.path(path)).transpose()
    }
    pub fn protection_skill(&self) -> String {
        let skills = &self.config.paths.skills;
        self.caller
            .skill(&format!("{skills}/propose-protected-change/SKILL.md"))
    }
    // DECISION: D253
    pub fn records(&self) -> Result<PathBuf> {
        Ok(self
            .path(&self.config.paths.runtime)?
            .join(protection::RECORDS))
    }
    // DECISION: D246
    pub fn mode_record(&self) -> Result<PathBuf> {
        Ok(self.records()?.join(mode::RECORD))
    }
    pub fn mode(&self) -> Result<Mode> {
        mode::read(&self.mode_record()?)
    }
    pub fn switch_mode(&self, mode: Mode) -> Result<()> {
        mode::write(&self.mode_record()?, mode)
    }
}
