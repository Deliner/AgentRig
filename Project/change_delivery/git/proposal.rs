use crate::settings_model::project_model::Context;
use crate::system_access::atomic_files::Overlay;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::Repository;
use anyhow::{Context as _, Result, ensure};
use std::path::PathBuf;

pub(super) fn mirror(context: &Context) -> Result<PathBuf> {
    Ok(fs::relative(&context.root, &context.config.paths.runtime)?.join("proposal"))
}

pub(super) fn bases(context: &Context) -> Result<PathBuf> {
    Ok(crate::project_config::runtime_records::records(context)?.join("proposed"))
}

pub(super) fn overlay(context: &Context) -> Result<Overlay> {
    let runtimes = [&context.config.paths.runtime, &context.committed.runtime];
    let [current, committed] = runtimes.map(|runtime| fs::relative(&context.root, runtime));
    Ok(Overlay {
        mirror: mirror(context)?,
        root: context.root.clone(),
        bases: bases(context)?,
        closed: vec![current?, committed?],
    })
}

pub fn track(context: &Context, written: &[PathBuf]) -> Result<()> {
    let overlay = overlay(context)?;
    written
        .iter()
        .try_for_each(|path| overlay.track(&context.root.join(path)))
}

// DECISION: D266
pub(super) fn run_operation(
    context: &Context,
    overlay: &Overlay,
    alone: impl FnOnce() -> Result<bool>,
) -> Result<Option<i32>> {
    let named = context.git_operation();
    let path = fs::relative(&context.root, &named)?;
    let Some(proposed) = fs::present(fs::read(&path))? else {
        return Ok(None);
    };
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
