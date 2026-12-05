// DECISION: D252
use crate::project_config::{Access, Command, Context, Kind};
use crate::shared::fs_with_context as fs;
use anyhow::{Context as _, Result, bail};
use std::path::PathBuf;

// DECISION: D252
pub(super) fn closed(
    context: &Context,
    name: &str,
    command: &Command,
    access: Access,
) -> Result<Vec<PathBuf>> {
    let chosen_by_the_caller = command.argv.is_empty();
    match access {
        Access::Project if chosen_by_the_caller => {}
        Access::Project | Access::ReadOnly | Access::Unconfined => return Ok(Vec::new()),
    }
    let mode = context.mode()?;
    context
        .protection
        .closed(mode)
        .map(|closed| {
            let path = context.root.join(closed.path);
            let present = fs::try_exists(&path)?;
            if present {
                return Ok(path);
            }
            let shown = closed.path.display();
            match closed.kind {
                Kind::Directory => fs::create_dir_all(&path)
                    .with_context(|| format!("{name} is not run"))?,
                Kind::File => bail!(
                    "{name} is not run: {shown} is closed to the agent and missing, so the sandbox cannot refuse writing it; ask the user to restore it"
                ),
            }
            Ok(path)
        })
        .collect()
}
