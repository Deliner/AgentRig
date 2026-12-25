use super::approval;
use super::integration;
use super::mode;
use super::pin;
use super::push::{committed, merged};
use super::sweep;
use crate::change_delivery::compaction;
use crate::change_delivery::gate;
use crate::command_runner::jobs;
use crate::project_memory;
use crate::settings_model::project_model::{Context, Mode};
use crate::system_access::console;
use anyhow::{Context as _, Result, bail, ensure};

pub fn start(context: &Context, name: &str) -> Result<i32> {
    let settings = &context.config.git;
    let repository =
        crate::system_access::vcs::Repository::require(&context.root, "feature-start")?;
    let _turn = project_memory::queue_turn(context)?;
    let card = project_memory::admit_branch(context, name)?;
    if let Some(branch) = project_memory::branch_of(context, &repository, &card)? {
        let refusal = format!("{card} already has the branch {branch}; continue on that branch");
        project_memory::open_scratch(context, &branch).with_context(|| refusal.clone())?;
        bail!(refusal);
    }
    let branch = integration::start(&repository, settings, name)?;
    console::stdout(&branch);
    let scratch = project_memory::open_scratch(context, &branch)
        .with_context(|| format!("{branch} is started without a directory for temporary files"))?;
    if let Some(scratch) = scratch {
        console::stdout(format!("temporary files: {}", scratch.display()));
    }
    Ok(0)
}

// DECISION: D230
pub fn merge(context: &Context) -> Result<i32> {
    let settings = &context.config.git;
    let repository = crate::system_access::vcs::Repository::require(&context.root, "integration")?;
    let (feature, code) = integration::integrate(
        &repository,
        context,
        |tip| {
            approval::settled(context, &repository)?;
            checked(context, tip)
        },
        |args| integration::execute_vcs(&repository, args),
    )?;
    let passed = code == 0;
    if passed {
        console::stdout(format!("merged {feature}; branch retained"));
        compaction::require(context)?;
        let pushed = merged(&repository, settings, &feature);
        let cleaned = cleanup_jobs(context, &feature)?;
        let emptied = remove_scratch(context, &feature);
        let swept = sweep::ignored(context, &repository);
        console::stdout(compaction::instruction());
        return Ok(cleaned.max(pushed).max(emptied).max(swept));
    }
    Ok(code)
}

pub fn push(context: &Context) -> Result<i32> {
    let repository = crate::system_access::vcs::Repository::require(&context.root, "feature-push")?;
    committed(&repository, &context.config.git)
}

// DECISION: D246
pub fn propose_pin(context: &Context, reference: &str) -> Result<i32> {
    match crate::project_config::runtime_records::mode(context)? {
        Mode::Master => mode::pin(context, reference, |head| checked(context, head)),
        Mode::Slave => pin::propose(context, reference),
    }
}

pub(super) fn checked(context: &Context, revision: &str) -> Result<i32> {
    let code = gate::branch(&context.root, &context.config.git.base)?;
    let passed = code == 0;
    if passed {
        let evidence = project_memory::observed_checks(context);
        let same_revision = evidence["last_run"]["revision"] == revision;
        ensure!(
            evidence["current"] == true && same_revision,
            "checked merge inputs changed; preserve the native operation and retry after repairing the checks"
        );
    }
    Ok(code)
}

fn remove_scratch(context: &Context, feature: &str) -> i32 {
    match project_memory::remove_scratch(context, feature) {
        Ok(()) => 0,
        Err(error) => {
            console::stderr(format!(
                "merge succeeded; the temporary files of the card remain: {error:#}; delete them by hand"
            ));
            1
        }
    }
}

fn cleanup_jobs(context: &Context, feature: &str) -> Result<i32> {
    let identified = jobs::owner().is_some();
    let anonymous = !identified;
    if anonymous {
        return Ok(0);
    }
    match jobs::clean_jobs(context, Some(feature)) {
        Ok(report) => {
            let failed = report["errors"]
                .as_array()
                .is_some_and(|errors| !errors.is_empty());
            console::stdout(format!("post-merge cleanup: {report}"));
            if failed {
                console::stderr(format!(
                    "merge succeeded; cleanup failed. Retry job-cleanup --branch {feature}"
                ));
            }
            Ok(i32::from(failed))
        }
        Err(error) => {
            console::stderr(format!(
                "merge succeeded; cleanup failed: {error}. Retry job-cleanup --branch {feature}"
            ));
            Ok(1)
        }
    }
}
