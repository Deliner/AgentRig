use super::calling_agent::Caller;
use super::config::{Config, Paths};
use super::hooks::Route;
use super::protection::Protection;
use std::path::PathBuf;

pub struct Context {
    pub root: PathBuf,
    pub config: Config,
    // DECISION: D298
    pub project_skills: Vec<Route>,
    pub committed: Paths,
    pub runtime: PathBuf,
    pub cargo_target: Option<PathBuf>,
    pub caller: Caller,
    pub protection: Protection,
}
impl Context {
    // DECISION: D298
    pub fn skill_routes(&self) -> impl Iterator<Item = &Route> {
        self.config.hooks.routes.iter().chain(&self.project_skills)
    }
    pub fn protection_skill(&self) -> String {
        let skills = &self.config.paths.skills;
        self.caller
            .skill(&format!("{skills}/propose-protected-change/SKILL.md"))
    }
    // DECISION: D266
    pub fn git_operation(&self) -> String {
        format!("{}/git-operation.json", self.config.paths.runtime)
    }
}
