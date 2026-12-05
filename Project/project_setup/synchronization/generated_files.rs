// DECISION: D262
use crate::project_setup::bundle::{self, Justfile};
use crate::shared::console;
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::Context;
use anyhow::{Context as _, Result};

pub fn sync(context: &Context) -> Result<i32> {
    let stale = stale(context, bundle::justfiles(&context.config)?)?;
    let current = stale.is_empty();
    if current {
        console::stdout("the generated files match the configuration");
    }
    for file in stale {
        write(context, &file)?;
        console::stdout(format!("updated {}", file.path));
    }
    Ok(0)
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
