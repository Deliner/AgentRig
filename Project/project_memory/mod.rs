// DECISION: D019
// DECISION: D016
// DECISION: D013
// DECISION: D009
// DECISION: D008
// DECISION: D002
mod briefing;
mod card_text;
mod cards;
mod check_evidence;
mod documents;
mod glossary;
mod registry;
mod resume;
mod state;
#[cfg(test)]
mod tests;
pub use briefing::{GLOSSARY, NORTH_STAR, briefing};
pub use cards::{ARCHIVE, BACKLOG, CARD_DIRECTORIES, PLAN, STORED_MATERIALS, active_card};
pub use check_evidence::{
    Attempt, Input, native_index, report as report_checks, resume as observed_checks,
};
pub use registry::{Catalog, NEXT};
pub use resume::run as resume;
pub use state::{reset_state, state_holds_notes, state_template};

use crate::shared::fs_with_context as fs;
use crate::shared::paths::globs;
use crate::shared::project_model::Context;
use crate::structural_lint::targeting::file_discovery;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const ASSETS: &str = "Assets";

pub fn shown(context: &Context, catalog: Catalog, id: &str) -> Result<String> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    registry::lookup(&memory, catalog, id)
}

pub fn live_numbers(context: &Context) -> Result<BTreeSet<String>> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    Ok(registry::Numbers::read(&memory)?.live())
}

// DECISION: D216
pub fn check_with_history(context: &Context, root: &Path, revision: Option<&str>) -> Result<i32> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    let candidate = registry::Candidate { root, revision };
    let planned = registry::check_history(context, &candidate, PLAN)?;
    cards::check(context, &memory, &planned)?;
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
