use crate::command_runner::jobs::pid_reuse_guard::Identity;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::path::Path;

const RECORD: &str = "launcher.json";

pub fn save_launcher(directory: &Path, launcher: Option<&Identity>) -> Result<()> {
    crate::system_access::atomic_files::save_json(&directory.join(RECORD), &launcher)
}

pub fn launcher(directory: &Path) -> Result<Option<Identity>> {
    let Some(saved) = fs::present(fs::read(directory.join(RECORD)))? else {
        return Ok(None);
    };
    Ok(serde_json::from_slice(&saved)?)
}
