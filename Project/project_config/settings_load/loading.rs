use super::config_files::{project_root, read};
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::{Agent, Caller, Context, Protection};
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn load(root: &Path) -> Result<Context> {
    let root = project_root(root)?;
    let config = read(&root)?;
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
fn inside(root: &Path, value: &str) -> Result<PathBuf> {
    Ok(fs::relative(root, value)?.strip_prefix(root)?.to_owned())
}
