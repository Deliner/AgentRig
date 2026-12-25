use super::cards;
use super::cards::{ARCHIVE, CARD_DIRECTORIES, Known, PLAN};
use super::documents;
use super::glossary;
use super::registry;
use super::state;
use crate::settings_model::paths::globs;
use crate::settings_model::project_model::Context;
use crate::structural_lint::targeting::file_discovery;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::path::{Path, PathBuf};

const ASSETS: &str = "Assets";

pub fn check_with_history(context: &Context, root: &Path, revision: Option<&str>) -> Result<i32> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    let candidate = registry::Candidate { root, revision };
    let known = Known {
        planned: registry::check_history(context, &candidate, PLAN)?,
        archived: registry::merged(context, &candidate, ARCHIVE)?,
        invariants: registry::invariants(&memory)?,
    };
    cards::check(context, &memory, &known)?;
    let files = file_discovery::maintained_files(&context.root, &globs(&[])?)?;
    let kept: Vec<PathBuf> = CARD_DIRECTORIES
        .into_iter()
        .chain([ASSETS])
        .map(|directory| Path::new(&context.config.paths.memory).join(directory))
        .collect();
    let searched = registry::Searched {
        root: &context.root,
        files: &files,
        cards: &kept,
    };
    registry::check(context, &searched)?;
    documents::sections(&memory.join("State.md"), state::STATE_SECTIONS)?;
    glossary::check(&memory)?;
    Ok(0)
}
