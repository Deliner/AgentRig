use crate::shared::atomic_files::Overlay;
use crate::shared::console;
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::Context;
use crate::shared::vcs::Repository;
use anyhow::{Context as _, Result, ensure};
use std::path::PathBuf;

pub(super) fn mirror(context: &Context) -> Result<PathBuf> {
    Ok(fs::relative(&context.root, &context.config.paths.runtime)?.join("proposal"))
}

// DECISION: D266
pub(super) fn run_operation(
    context: &Context,
    overlay: &Overlay<'_>,
    alone: impl FnOnce() -> Result<bool>,
) -> Result<Option<i32>> {
    let named = context.git_operation();
    let path = fs::relative(&context.root, &named)?;
    let Some(proposed) = fs::present(fs::read(&path))? else {
        return Ok(None);
    };
    // DECISION: D267
    let waiting = overlay.pending()? || !alone()?;
    ensure!(
        !waiting,
        "a git operation in {named} waits for approval beside proposed files, a change of protected files or a new lint exception; nothing ran; remove the operation, or commit or remove the rest"
    );
    let args = arguments(&proposed).with_context(|| {
        format!("{named} must hold a JSON list of git's arguments; nothing ran")
    })?;
    fs::remove_file(&path)?;
    let shown = serde_json::to_string(&args)?;
    console::stdout(format!("running once, as you approved: git {shown}"));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let repository = Repository::require(&context.root, "approve")?;
    super::integration::execute_vcs(&repository, &args).map(Some)
}

fn arguments(proposed: &[u8]) -> Result<Vec<String>> {
    let args: Vec<String> = serde_json::from_slice(proposed)?;
    ensure!(!args.is_empty(), "the list is empty");
    Ok(args)
}
