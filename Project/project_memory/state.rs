use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::path::Path;

pub(super) const STATE_SECTIONS: &[&str] = &[
    "Focus",
    "Workspace",
    "Progress",
    "Verification",
    "Blockers",
    "Next action",
];
// DECISION: D191
pub fn state_template() -> String {
    let sections: Vec<String> = STATE_SECTIONS
        .iter()
        .map(|heading| format!("## {heading}\n\nNot recorded.\n"))
        .collect();
    format!("# State\n\n{}", sections.join("\n"))
}
// DECISION: D191
pub fn reset_state(path: &Path) -> Result<()> {
    fs::write(path, state_template())?;
    Ok(())
}
// DECISION: D191
pub fn state_holds_notes(path: &Path, committed: &[u8]) -> Result<bool> {
    let Some(working) = fs::present(fs::read(path))? else {
        return Ok(false);
    };
    Ok(working != state_template().as_bytes() && working != committed)
}
