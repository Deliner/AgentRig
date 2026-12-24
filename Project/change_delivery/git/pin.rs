// DECISION: D218
use super::approved_changes::requested_weakening;
use crate::command_runner::catalog_commands;
use crate::settings_model::paths::globs;
use crate::settings_model::project_model::Context;
use crate::system_access::atomic_files::Overlay;
use crate::system_access::console;
use crate::system_access::vcs::{Repository, Revisions};
use anyhow::{Context as _, Result, ensure};
use std::path::Path;

pub(super) fn propose(context: &Context, reference: &str) -> Result<i32> {
    let pin = context
        .protection
        .pin()
        .context("propose-pin needs the setting git.pin")?;
    let repository = Repository::require(&context.root, "propose-pin")?;
    let revision = repository.resolve(reference)?;
    let pinned = descending(&repository, pin, &revision)?;
    let overlay = super::proposal::overlay(context)?;
    overlay.propose(pin, format!("{revision}\n").as_bytes())?;
    let revisions = Revisions {
        from: &pinned,
        to: &revision,
    };
    let listed = listed(&sources(context, &repository, revisions)?);
    let weakened = weakened(&requested_weakening(context, &repository, &overlay)?);
    console::stdout(format!(
        "Prepared the pin {revision}.\nSource files changed since the pinned {pinned}:\n  {listed}\n{weakened}Ask the user to type `! just approve` in Claude Code or to run `just approve` in a terminal: it installs {revision} and only then pins it."
    ));
    Ok(0)
}

fn weakened(weakening: &[String]) -> String {
    let nothing = weakening.is_empty();
    if nothing {
        String::new()
    } else {
        format!(
            "The same approval would accept these weakened settings, name each one to the user:\n  {}\n",
            weakening.join("\n  ")
        )
    }
}

pub(super) fn install(
    context: &Context,
    repository: &Repository<'_>,
    overlay: &Overlay,
) -> Result<()> {
    let pin = context.protection.pin();
    let installer = context.config.git.install.as_deref();
    let (Some(pin), Some(_)) = (pin, installer) else {
        return Ok(());
    };
    let Some(proposed) = overlay.proposed(pin)? else {
        return Ok(());
    };
    let proposed = String::from_utf8(proposed)?;
    let proposed = proposed.trim();
    let revision = repository.resolve(proposed)?;
    ensure!(
        revision == proposed,
        "the proposed pin {proposed} must be a full commit hash"
    );
    descending(repository, pin, &revision)?;
    install_revision(context, &revision)
}

pub(super) fn install_revision(context: &Context, revision: &str) -> Result<()> {
    let Some(installer) = context.config.git.install.as_deref() else {
        return Ok(());
    };
    let code = catalog_commands::run(context, installer, &[revision.to_owned()])?;
    ensure!(
        code == 0,
        "installing {revision} failed with exit code {code}; the pin is unchanged"
    );
    Ok(())
}

pub(super) fn descending(
    repository: &Repository<'_>,
    pin: &Path,
    revision: &str,
) -> Result<String> {
    let committed = String::from_utf8(repository.read("HEAD", pin)?)?;
    let pinned = committed.trim();
    let revisions = Revisions {
        from: pinned,
        to: revision,
    };
    let forward = repository.ancestor(revisions)?;
    ensure!(
        forward,
        "revision {revision} does not descend from the pinned {pinned}"
    );
    Ok(pinned.to_owned())
}

pub(super) fn sources(
    context: &Context,
    repository: &Repository<'_>,
    revisions: Revisions<'_>,
) -> Result<Vec<String>> {
    let sources = globs(&context.config.paths.sources)?;
    Ok(repository
        .changed_paths(revisions)?
        .into_iter()
        .filter(|path| sources.is_match(path))
        .collect())
}

pub(super) fn listed(sources: &[String]) -> String {
    let unchanged = sources.is_empty();
    if unchanged {
        "none".to_owned()
    } else {
        sources.join("\n  ")
    }
}
