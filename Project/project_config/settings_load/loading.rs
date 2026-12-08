use super::config_files::{project_root, read};
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::{
    Agent, Caller, Config, Context, Named, Paths, Protection, VERSION, kept_values,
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
    let hook_files = hook_files(&root, &config);
    let protection = Protection::of(&config, hook_files, |value| inside(&root, value))?;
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
// DECISION: D280
fn hook_files(root: &Path, config: &Config) -> Vec<Named> {
    let words = config.hooks.project.iter().flat_map(|hook| hook.argv());
    words.filter_map(|word| named_file(root, word)).collect()
}
fn named_file(root: &Path, word: &str) -> Option<Named> {
    let option = word.starts_with('-');
    let value = if option {
        word.split_once('=')?.1
    } else {
        word
    };
    let path = fs::rooted(root, value)?;
    let there = root.join(&path);
    let file = there.is_file();
    let unwritten = !there.exists() && value.contains('/');
    let written_or_awaited = file || unwritten;
    let named = written_or_awaited && !path.as_os_str().is_empty();
    named.then_some(Named {
        path,
        absent: unwritten,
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
