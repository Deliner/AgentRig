// DECISION: D262
use crate::project_setup::bundle::{self, Justfile};
use crate::shared::console;
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::Context;
use crate::shared::vcs::Repository;
use anyhow::{Context as _, Result};
use std::path::Path;

pub fn sync(context: &Context) -> Result<i32> {
    let stale = stale(context, bundle::justfiles(&context.config)?)?;
    let current = stale.is_empty();
    if current {
        console::stdout("the generated files match the configuration");
    }
    update(context, stale)?;
    Ok(0)
}
// DECISION: D265
pub fn renewal(context: &Context) -> Result<fn(&Context) -> Result<()>> {
    let followed = stale(context, bundle::justfiles(&context.config)?)?.is_empty();
    Ok(if followed { renew } else { keep })
}
fn renew(context: &Context) -> Result<()> {
    update(
        context,
        stale(context, bundle::justfiles(&context.config)?)?,
    )
}
fn keep(_: &Context) -> Result<()> {
    Ok(())
}
fn update(context: &Context, files: Vec<Justfile>) -> Result<()> {
    for file in files {
        write(context, &file)?;
        console::stdout(format!("updated {}", file.path));
    }
    Ok(())
}
// DECISION: D264
pub fn guard(context: &Context, load: fn(&Path) -> Result<Context>) -> Result<i32> {
    let export = Repository::require(&context.root, "commit guard")?.export_index()?;
    let staged = load(export.path())?;
    let drifted: Vec<String> = stale(&staged, bundle::justfiles(&staged.config)?)?
        .into_iter()
        .map(|file| file.path)
        .collect();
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
fn stale(context: &Context, generated: Vec<Justfile>) -> Result<Vec<Justfile>> {
    let mut stale = Vec::new();
    for file in generated {
        let outdated = !holds(context, &file)?;
        if outdated {
            stale.push(file);
        }
    }
    Ok(stale)
}
fn holds(context: &Context, file: &Justfile) -> Result<bool> {
    let path = fs::relative(&context.root, &file.path)?;
    let contents = fs::present(fs::read(&path))?;
    Ok(contents.is_some_and(|contents| contents == file.source.as_bytes()))
}
fn write(context: &Context, file: &Justfile) -> Result<()> {
    let path = fs::relative(&context.root, &file.path)?;
    let parent = path.parent().context("a generated file needs a parent")?;
    fs::create_dir_all(parent)?;
    fs::write(path, &file.source)?;
    Ok(())
}
