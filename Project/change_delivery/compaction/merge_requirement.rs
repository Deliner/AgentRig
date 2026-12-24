// DECISION: D230
use crate::settings_model::project_model::Context;
use crate::system_access::atomic_files::{load_json, save_json, save_json_creating_parent};
use anyhow::Result;
use std::path::{Path, PathBuf};

const RECORD: &str = "compaction";
// DECISION: D277
const INSTRUCTION: &str = concat!(
    include_str!("merge-instruction.txt"),
    " ",
    include_str!("summary-rule.txt")
);

// DECISION: D277
pub const SUMMARY_RULE: &str = include_str!("summary-rule.txt");

fn location(context: &Context) -> Result<PathBuf> {
    Ok(crate::project_config::runtime_records::records(context)?.join(RECORD))
}

fn required(location: &Path) -> Result<bool> {
    Ok(load_json::<bool>(location)?.is_some_and(|required| required))
}

pub fn instruction() -> &'static str {
    INSTRUCTION.trim_end()
}

pub fn require(context: &Context) -> Result<()> {
    save_json_creating_parent(&location(context)?, &true)
}

pub fn due(context: &Context) -> Result<Option<&'static str>> {
    Ok(required(&location(context)?)?.then(instruction))
}

pub fn lift(context: &Context) -> Result<()> {
    let location = location(context)?;
    let pending = required(&location)?;
    if pending {
        save_json(&location, &false)?;
    }
    Ok(())
}
