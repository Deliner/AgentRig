use super::config_files::{project_root, read};
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::{
    Agent, Caller, Config, Context, Paths, Protection, VERSION, kept_values,
};
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn load(root: &Path) -> Result<Context> {
    loaded(root, |_| {})
}
// DECISION: D273
pub fn load_adopting(root: &Path) -> Result<Context> {
    loaded(root, |config| VERSION.clone_into(&mut config.runtime))
}
fn loaded(root: &Path, adopt: fn(&mut Config)) -> Result<Context> {
    let root = project_root(root)?;
    let mut config = read(&root)?;
    adopt(&mut config);
    config.validate(&root)?;
    let runtime = fs::relative(&root, &config.paths.runtime)?;
    let protection = Protection::of(&config, |value| inside(&root, value))?;
    let caller = Caller {
        root: root.clone(),
        skills: config.paths.skills.clone().into(),
        agent: Agent::calling(),
    };
    Ok(Context {
        root,
        config,
        runtime,
        cargo_target: None,
        caller,
        protection,
    })
}
// DECISION: D276
pub fn kept_paths(root: &Path, settings: &Paths) -> Result<Vec<PathBuf>> {
    let kept = kept_values(settings);
    kept.iter().map(|value| inside(root, value)).collect()
}
fn inside(root: &Path, value: &str) -> Result<PathBuf> {
    Ok(fs::relative(root, value)?.strip_prefix(root)?.to_owned())
}
