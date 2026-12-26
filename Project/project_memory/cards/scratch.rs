use super::branch::carried_card;
use super::removal::remove;
use super::shelf::parse;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::{Result, ensure};
use std::path::{Path, PathBuf};

pub const SCRATCH: &str = ".tmp";
const IGNORE_FILE: &str = ".gitignore";
const EVERYTHING: &str = "*\n";

// DECISION: D303
pub fn open_scratch(context: &Context, branch: &str) -> Result<Option<PathBuf>> {
    let Some(card) = carried_card(context, branch) else {
        return Ok(None);
    };
    area(context)?;
    let shown = Path::new(SCRATCH).join(card);
    fs::create_dir_all(context.root.join(&shown))?;
    let ignore = context.root.join(SCRATCH).join(IGNORE_FILE);
    let unguarded = !fs::try_exists(&ignore)?;
    if unguarded {
        fs::write(ignore, EVERYTHING)?;
    }
    Ok(Some(shown))
}
pub fn remove_scratch(context: &Context, branch: &str) -> Result<()> {
    let Some(card) = carried_card(context, branch) else {
        return Ok(());
    };
    match scratch_of(context, &card)? {
        Some(shown) => remove(&context.root.join(shown)),
        None => Ok(()),
    }
}
pub fn scratch_of(context: &Context, card: &str) -> Result<Option<PathBuf>> {
    let Some(area) = area(context)? else {
        return Ok(None);
    };
    let found = fs::present(fs::symlink_metadata(area.join(card)))?;
    Ok(found.map(|_| Path::new(SCRATCH).join(card)))
}
pub fn kept_scratch(context: &Context) -> Result<Vec<PathBuf>> {
    let Some(area) = area(context)? else {
        return Ok(Vec::new());
    };
    let mut kept = vec![area.join(IGNORE_FILE)];
    for entry in fs::read_dir(&area)? {
        let entry = entry?;
        let name = entry.file_name();
        let of_a_card = name
            .to_str()
            .is_some_and(|name| parse(&context.config.key, name).is_some());
        if of_a_card {
            kept.push(entry.path());
        }
    }
    Ok(kept)
}
fn area(context: &Context) -> Result<Option<PathBuf>> {
    let area = context.root.join(SCRATCH);
    let Some(metadata) = fs::present(fs::symlink_metadata(&area))? else {
        return Ok(None);
    };
    ensure!(
        metadata.is_dir(),
        "{SCRATCH} must be a directory of the project, not a link or a file"
    );
    Ok(Some(area))
}
