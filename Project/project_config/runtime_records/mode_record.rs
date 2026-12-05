// DECISION: D246
use crate::shared::atomic_files::{load_json, save_json_creating_parent};
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::{Context, Mode, RECORDS};
use anyhow::Result;
use std::path::{Path, PathBuf};

const RECORD: &str = "mode";

// DECISION: D253
fn records_in(root: &Path, runtime: &str) -> Result<PathBuf> {
    Ok(fs::relative(root, runtime)?.join(RECORDS))
}
pub fn records(context: &Context) -> Result<PathBuf> {
    records_in(&context.root, &context.config.paths.runtime)
}
pub fn mode_record(context: &Context) -> Result<PathBuf> {
    Ok(records(context)?.join(RECORD))
}
// DECISION: D276
pub fn mode_in(root: &Path, runtime: &str) -> Result<Mode> {
    Ok(load_json(&records_in(root, runtime)?.join(RECORD))?.unwrap_or(Mode::Slave))
}
pub fn mode(context: &Context) -> Result<Mode> {
    mode_in(&context.root, &context.config.paths.runtime)
}
pub fn switch_mode(context: &Context, mode: Mode) -> Result<()> {
    save_json_creating_parent(&mode_record(context)?, &mode)
}
