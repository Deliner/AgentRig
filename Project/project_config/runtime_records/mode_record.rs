// DECISION: D246
use crate::shared::atomic_files::{load_json, save_json_creating_parent};
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::{Context, Mode, RECORDS};
use anyhow::Result;
use std::path::PathBuf;

const RECORD: &str = "mode";

// DECISION: D253
pub fn records(context: &Context) -> Result<PathBuf> {
    Ok(fs::relative(&context.root, &context.config.paths.runtime)?.join(RECORDS))
}
pub fn mode_record(context: &Context) -> Result<PathBuf> {
    Ok(records(context)?.join(RECORD))
}
pub fn mode(context: &Context) -> Result<Mode> {
    Ok(load_json(&mode_record(context)?)?.unwrap_or(Mode::Slave))
}
pub fn switch_mode(context: &Context, mode: Mode) -> Result<()> {
    save_json_creating_parent(&mode_record(context)?, &mode)
}
