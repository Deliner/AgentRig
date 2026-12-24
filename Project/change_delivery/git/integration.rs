use super::state::State;
use crate::change_delivery::review;
use crate::command_runner::jobs;
use crate::command_runner::sandbox::CATALOG_ROOT;
use crate::settings_model::paths::globs;
use crate::settings_model::project_model::Context as ProjectContext;
use crate::settings_model::project_model::Git;
use crate::system_access::vcs::{Repository, Revisions};
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeSet, ffi::OsStr, os::unix::ffi::OsStrExt, path::PathBuf};

pub(super) fn execute_vcs(repository: &Repository<'_>, args: &[&str]) -> Result<i32> {
    let mut command = repository.command(args);
    // DECISION: D285
    command.env_remove(CATALOG_ROOT);
    jobs::streamed(&mut command)
}

pub(super) fn start(repository: &Repository, settings: &Git, name: &str) -> Result<String> {
    let branch = format!("{}{name}", settings.prefix);
    let observed = repository.observe()?;
    ensure!(
        observed.branch == settings.base,
        "start from {}",
        settings.base
    );
    ensure!(
        observed.operation.is_none(),
        "finish or abort the pending VCS operation before starting a feature"
    );
    repository.run(&["check-ref-format", "--branch", &branch])?;
    repository.run(&["switch", "-c", &branch])?;
    Ok(branch)
}

// DECISION: D191
pub(super) fn integrate(
    repository: &Repository,
    context: &ProjectContext,
    check: impl FnOnce(&str) -> Result<i32>,
    mut run: impl FnMut(&[&str]) -> Result<i32>,
) -> Result<(String, i32)> {
    let settings = &context.config.git;
    let feature = feature_branch(repository, settings)?;
    let state = State::of(context)?;
    clean(repository, &[".", &state.excluded()])?;
    let base = repository.tip(&settings.base)?;
    spare_kept(repository, settings, &base)?;
    review::answered(repository, context)?;
    let code = state.commit_reset(repository, &mut run)?;
    let failed = code != 0;
    if failed {
        return Ok((feature, code));
    }
    let code = rebase_divergent(repository, &base, &mut run)?;
    let failed = code != 0;
    if failed {
        return Ok((feature, code));
    }
    review::answered(repository, context)?;
    let tip = repository.tip(&feature)?;
    let code = check(&tip)?;
    let failed = code != 0;
    if failed {
        return Ok((feature, code));
    }
    clean(repository, &[])?;
    let checked = Revisions {
        from: &base,
        to: &tip,
    };
    select_base(repository, settings, &feature, checked)?;
    let message = format!("Merge branch '{feature}'");
    let code = run(&["merge", "--no-ff", "-m", &message, &tip])?;
    Ok((feature, code))
}

fn feature_branch(repository: &Repository, settings: &Git) -> Result<String> {
    let feature = repository.observe()?.branch;
    ensure!(
        feature.starts_with(&settings.prefix),
        "integration requires a {} branch",
        settings.prefix
    );
    Ok(feature)
}

fn spare_kept(repository: &Repository, settings: &Git, base: &str) -> Result<()> {
    let keep = globs(&settings.keep)?;
    let ignored = [
        "ls-files",
        "-z",
        "--others",
        "--ignored",
        "--exclude-standard",
    ];
    let checked_out = checked_out(repository, base)?;
    let overwritten: Vec<String> = listed(repository, &ignored)?
        .into_iter()
        .filter(|file| file.ancestors().any(|path| keep.is_match(path)))
        .filter(|file| file.ancestors().any(|path| checked_out.contains(path)))
        .map(|file| file.display().to_string())
        .collect();
    ensure!(
        overwritten.is_empty(),
        "the merge would overwrite these ignored files of git.keep with versions that the base or an earlier commit of the branch tracks: {}; move them aside and put them back after the merge",
        overwritten.join(", ")
    );
    Ok(())
}

fn checked_out(repository: &Repository, base: &str) -> Result<BTreeSet<PathBuf>> {
    let tree = ["ls-tree", "-rz", "--name-only", "--full-tree", base];
    let replayed = format!("{base}..HEAD");
    let changes = [
        "log",
        "-z",
        "-m",
        "--format=",
        "--name-only",
        "--no-renames",
        replayed.as_str(),
        "--",
    ];
    let mut paths = listed(repository, &tree)?;
    let rebased = divergent(repository, base)?;
    if rebased {
        paths.extend(listed(repository, &changes)?);
    }
    Ok(paths)
}

fn listed(repository: &Repository, args: &[&str]) -> Result<BTreeSet<PathBuf>> {
    let paths = repository.run(args)?;
    Ok(paths
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| PathBuf::from(OsStr::from_bytes(path)))
        .collect())
}

fn rebase_divergent(
    repository: &Repository,
    base: &str,
    run: &mut impl FnMut(&[&str]) -> Result<i32>,
) -> Result<i32> {
    let rebased = divergent(repository, base)?;
    if rebased {
        return run(&["rebase", "--rebase-merges", base]);
    }
    Ok(0)
}

fn divergent(repository: &Repository, base: &str) -> Result<bool> {
    let contained = repository.ancestor(Revisions {
        from: base,
        to: "HEAD",
    })?;
    Ok(!contained)
}

fn select_base(
    repository: &Repository,
    settings: &Git,
    feature: &str,
    checked: Revisions,
) -> Result<()> {
    switch_or_restore(repository, &settings.base)?;
    let unchanged =
        repository.tip(&settings.base)? == checked.from && repository.ancestor(checked)?;
    let base_advanced = !unchanged;
    if base_advanced {
        switch_or_restore(repository, feature)?;
        anyhow::bail!("base advanced during integration; retry from the feature branch");
    }
    Ok(())
}

fn switch_or_restore(repository: &Repository, branch: &str) -> Result<()> {
    let target = repository.tip(branch)?;
    let Err(refused) = repository.run(&["switch", branch]) else {
        return Ok(());
    };
    repository
        .run(&["read-tree", "-m", "-u", &target, "HEAD"])
        .with_context(|| format!("{refused:#}"))?;
    Err(refused)
}

pub(super) fn clean(repository: &Repository, pathspecs: &[&str]) -> Result<()> {
    let status = ["status", "--porcelain", "--untracked-files=all", "--"];
    let pending = repository.run(&[&status[..], pathspecs].concat())?;
    ensure!(
        pending.is_empty(),
        "working tree must be clean; preserve or commit pending changes first:\n{}",
        String::from_utf8_lossy(&pending)
    );
    Ok(())
}
