use super::config_files::{project_root, read};
use super::guarded_paths::{committed_paths, inside, located};
use crate::settings_model::diagnostics::named_skills::project_routes;
use crate::settings_model::project_model::{
    Agent, Caller, Config, Context, Enforcement, FILE, Named, Protection, VERSION,
};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result, ensure};
use std::path::{Path, PathBuf};

// DECISION: D280
const SHELL: &str = "'\"`;|&<>()=";

pub fn load(root: &Path) -> Result<Context> {
    loaded(root, |_| {})
}
pub fn load_adopting(root: &Path) -> Result<Context> {
    loaded(root, |config| VERSION.clone_into(&mut config.runtime))
}
fn loaded(root: &Path, adopt: fn(&mut Config)) -> Result<Context> {
    let root = project_root(root)?;
    let mut config = read(&root)?;
    adopt(&mut config);
    config.validate(&root)?;
    // DECISION: D298
    let project_skills = project_routes(&root, &config.paths)?;
    config.paths.memory = memory(&root, &config.paths.memory).context(FILE)?;
    let runtime = fs::relative(&root, &config.paths.runtime)?;
    let committed = committed_paths(&root, &config.paths)?;
    let enforcement = Enforcement {
        config: &config,
        committed: &committed,
        hook_files: hook_files(&root, &config)?,
    };
    let protection = Protection::of(enforcement, |value| inside(&root, value))?;
    let caller = Caller {
        root: root.clone(),
        skills: config.paths.skills.clone().into(),
        agent: Agent::calling(),
    };
    Ok(Context {
        root,
        config,
        project_skills,
        committed,
        runtime,
        cargo_target: None,
        caller,
        protection,
    })
}
// DECISION: D280
fn hook_files(root: &Path, config: &Config) -> Result<Vec<Named>> {
    let words = config.hooks.project.iter().flat_map(|hook| hook.argv());
    words
        .flat_map(|word| values_in(word))
        .filter_map(|word| named_file(root, word).transpose())
        .collect()
}
fn values_in(word: &str) -> impl Iterator<Item = &str> {
    let parts = word.split(|part: char| part.is_whitespace() || SHELL.contains(part));
    std::iter::once(word).chain(parts)
}
fn named_file(root: &Path, word: &str) -> Result<Option<Named>> {
    let option = word.starts_with('-');
    let value = if option {
        let Some((_, value)) = word.split_once('=') else {
            return Ok(None);
        };
        value
    } else {
        word
    };
    let Some(path) = fs::rooted(root, value) else {
        return Ok(None);
    };
    let there = root.join(&path);
    let file = there.is_file();
    let unwritten = !there.exists() && value.contains('/');
    let written_or_awaited = file || unwritten;
    let no_file = !written_or_awaited || path.as_os_str().is_empty();
    if no_file {
        return Ok(None);
    }
    Ok(Some(Named {
        located: located(root, value)?,
        absent: unwritten,
    }))
}
fn memory(root: &Path, value: &str) -> Result<String> {
    let named: PathBuf = root.join(value).components().collect();
    let linked = named
        .ancestors()
        .take_while(|path| *path != root)
        .any(|path| fs::symlink_metadata(path).is_ok_and(|found| found.is_symlink()));
    let resolved = fs::relative(root, value)?;
    let stored = resolved.strip_prefix(root)?;
    let own = !linked && !stored.as_os_str().is_empty();
    ensure!(
        own,
        "paths.memory must name a directory below the project root and pass no symbolic link: {value}"
    );
    let stored = stored.to_str().context("paths.memory must be UTF-8")?;
    Ok(stored.to_owned())
}
