// DECISION: D246
use super::integration;
use super::pin;
use super::state::State;
use crate::command_runner::sandbox::catalog_run;
use crate::settings_model::project_model::{Context, Mode};
use crate::system_access::atomic_files::replace;
use crate::system_access::console;
use crate::system_access::vcs::{Repository, Revisions};
use anyhow::{Context as _, Result, ensure};

pub fn switch(context: &Context, mode: Mode) -> Result<i32> {
    let requested = catalog_run(&context.root)?;
    ensure!(
        !requested,
        "only the user switches the mode, so this does not run inside a catalog command"
    );
    crate::project_config::runtime_records::switch_mode(context, mode)?;
    console::stdout(format!(
        "The user switched to {} until the next switch.",
        mode.described()
    ));
    Ok(0)
}

pub(super) fn pin(
    context: &Context,
    reference: &str,
    gate: impl FnOnce(&str) -> Result<i32>,
) -> Result<i32> {
    let file = context
        .protection
        .pin()
        .context("propose-pin needs the setting git.pin")?;
    let repository = Repository::require(&context.root, "propose-pin")?;
    let revision = repository.resolve(reference)?;
    let head = repository.resolve("HEAD")?;
    ensure!(
        revision == head,
        "in mode master propose-pin pins only HEAD, not {reference}"
    );
    integration::clean(&repository, &[".", &State::of(context)?.excluded()])?;
    let pinned = pin::descending(&repository, file, &revision)?;
    let code = gate(&revision)?;
    let failed = code != 0;
    if failed {
        return Ok(code);
    }
    pin::install_revision(context, &revision)?;
    let revisions = Revisions {
        from: &pinned,
        to: &revision,
    };
    let listed = pin::listed(&pin::sources(context, &repository, revisions)?);
    replace(&context.root.join(file), format!("{revision}\n").as_bytes())?;
    console::stdout(format!(
        "Pinned {revision} in mode master; commit {file} with State.\nSource files changed since the pinned {pinned}:\n  {listed}",
        file = file.display()
    ));
    Ok(0)
}
