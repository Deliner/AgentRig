// DECISION: D262
use super::installed_files;
use crate::project_setup::bundle::{self, Files};
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::Repository;
use anyhow::{Context as _, Result};
use std::path::Path;

// DECISION: D271
// DECISION: D272
pub fn sync(context: &Context) -> Result<i32> {
    let mut generated = justfiles(context)?;
    generated.extend(installed_files::supplied(context)?);
    let mut stale = stale(context, generated)?;
    stale.extend(bundle::outdated_registrations(context)?);
    stale.extend(bundle::outdated_settings(context)?);
    let links = installed_files::missing_links(context)?;
    register_hooks(context)?;
    let current = stale.is_empty() && links.is_empty();
    if current {
        console::stdout("the generated files match the configuration");
    }
    update(context, stale)?;
    installed_files::restore(context, links)?;
    Ok(0)
}
fn register_hooks(context: &Context) -> Result<()> {
    let Some(repository) = Repository::discover(&context.root)? else {
        return Ok(());
    };
    let directory = context.config.paths.service_path("hooks");
    let registered = repository.hooks_registered(&directory)?;
    if registered {
        return Ok(());
    }
    bundle::register_git_hooks(&repository, &directory)?;
    console::stdout(format!("registered the Git hooks of {directory}"));
    Ok(())
}
pub fn renewal(context: &Context) -> Result<fn(&Context) -> Result<()>> {
    let followed = stale(context, justfiles(context)?)?.is_empty();
    Ok(if followed { renew } else { keep })
}
fn renew(context: &Context) -> Result<()> {
    update(context, stale(context, justfiles(context)?)?)
}
fn keep(_: &Context) -> Result<()> {
    Ok(())
}
fn justfiles(context: &Context) -> Result<Files> {
    Ok(bundle::justfiles(&context.config)?
        .into_iter()
        .map(|file| (file.path, file.source.into_bytes()))
        .collect())
}
fn update(context: &Context, files: Files) -> Result<()> {
    for (path, contents) in files {
        write(context, &path, &contents)?;
        console::stdout(format!("updated {path}"));
    }
    Ok(())
}
// DECISION: D264
pub fn guard(context: &Context, load: fn(&Path) -> Result<Context>) -> Result<i32> {
    let repository = Repository::require(&context.root, "commit guard")?;
    let export = repository.export(&repository.staged_tree()?)?;
    let staged = load(export.path())?;
    let drifted: Vec<String> = stale(&staged, justfiles(&staged)?)?.into_keys().collect();
    let matching = drifted.is_empty();
    if matching {
        return Ok(0);
    }
    let paths = drifted.join(", ");
    console::stderr(format!(
        "AgentRig refused this commit: staged {paths} differs from what the staged configuration generates; run `just sync` and stage the result"
    ));
    Ok(1)
}
fn stale(context: &Context, generated: Files) -> Result<Files> {
    let mut stale = Files::new();
    for (path, contents) in generated {
        let installed = fs::present(fs::read(fs::relative(&context.root, &path)?))?;
        let outdated = installed.is_none_or(|installed| installed != contents);
        if outdated {
            stale.insert(path, contents);
        }
    }
    Ok(stale)
}
fn write(context: &Context, path: &str, contents: &[u8]) -> Result<()> {
    let path = fs::relative(&context.root, path)?;
    let parent = path.parent().context("a generated file needs a parent")?;
    fs::create_dir_all(parent)?;
    fs::write(path, contents)?;
    Ok(())
}
