use super::commands::{Command, Configured, Runner, validate_arguments};
use crate::{
    agent_hooks, change_delivery, command_runner,
    project_config::{Context, Mode},
    project_memory, project_setup,
    shared::{console, diagnostics, shared_options::forwarded},
};
use anyhow::{Result, bail};
use std::path::Path;

pub fn run(root: &Path, command: Command, args: &[String]) -> Result<i32> {
    match command {
        Command::Init => project_setup::init(root, args),
        Command::GuardCommit => guard_commit(root, args),
        Command::GuardReference => {
            let phase = args.first().map(String::as_str).unwrap_or("");
            change_delivery::guard_reference(root, phase)
        }
        Command::Check => {
            change_delivery::check_selected(root, change_delivery::check_arguments(args)?)
        }
        Command::Skill => print_skill(root, args),
        // DECISION: D251
        Command::Reassess => {
            agent_hooks::stated_reassessment(forwarded(args))?;
            Ok(0)
        }
        Command::Runner(runner) => run_runner(&Context::load(root)?, runner, args),
        Command::Configured(configured) => {
            validate_arguments(configured, args)?;
            configured_command(&Context::load(root)?, configured, args)
        }
    }
}
// DECISION: D247
// DECISION: D248
fn print_skill(root: &Path, args: &[String]) -> Result<i32> {
    let [name] = args else {
        bail!("usage: skill NAME");
    };
    console::stdout(diagnostics::skill_text(
        &diagnostics::skills_directory(root),
        name,
    )?);
    Ok(0)
}
fn run_runner(context: &Context, command: Runner, args: &[String]) -> Result<i32> {
    match command {
        Runner::JobStart => command_runner::background(context, args),
        Runner::JobRun => command_runner::background_run(context, args),
        Runner::Jobs(job) => {
            let runtime = context.path(&context.config.paths.runtime)?;
            command_runner::run_job_command(&runtime, job, args)
        }
    }
}
fn guard_commit(root: &Path, args: &[String]) -> Result<i32> {
    let unexpected = !args.is_empty();
    if unexpected {
        bail!("guard-commit takes no arguments");
    }
    let context = Context::load(root)?;
    // DECISION: D250
    match change_delivery::guard_commit(&context)? {
        change_delivery::Guarded::Exited(code) => Ok(code),
        change_delivery::Guarded::Unapproved(reasons) => {
            let proposed = diagnostics::proposal(&context.protection_skill());
            console::stderr(format!(
                "AgentRig refused this commit: {reasons}.\n\n{proposed}"
            ));
            Ok(1)
        }
    }
}

fn configured_command(context: &Context, command: Configured, args: &[String]) -> Result<i32> {
    match command {
        Configured::Doctor => project_setup::doctor(context),
        Configured::RuntimeAdd => project_setup::runtime_add(context),
        Configured::ConfigCheck => project_setup::config_check(context),
        Configured::FeatureStart => change_delivery::feature_start(context, &args[0]),
        Configured::FeatureMerge => change_delivery::feature_merge(context),
        Configured::FeaturePush => change_delivery::feature_push(context),
        Configured::StateReset => change_delivery::reset_state(context),
        Configured::Approve => change_delivery::approve(context),
        Configured::ProposePin => change_delivery::propose_pin(context, &args[0]),
        Configured::Master => change_delivery::switch_mode(context, Mode::Master),
        Configured::Slave => change_delivery::switch_mode(context, Mode::Slave),
        Configured::MemoryCheck => project_memory::check(context),
        Configured::Resume => {
            project_memory::resume(context)?;
            Ok(0)
        }
        Configured::Commands => {
            command_runner::list_tools(context)?;
            Ok(0)
        }
        Configured::Run => run_command(context, args),
        Configured::Report => {
            command_runner::report(context)?;
            project_memory::report_checks(context)?;
            Ok(0)
        }
    }
}

fn run_command(context: &Context, args: &[String]) -> Result<i32> {
    let (name, extra) = args
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("run COMMAND [-- ARGS]"))?;
    let extra = forwarded(extra);
    // DECISION: D254
    let code = command_runner::requested(context, name, extra)?;
    let failed = code != 0;
    let check = context
        .config
        .checks
        .iter()
        .find(|check| check.command.as_deref() == Some(name));
    if let Some(check) = check.filter(|_| failed) {
        let mut args = vec!["run".into(), name.into(), "--".into()];
        args.extend_from_slice(extra);
        let rerun = diagnostics::rerun(&context.root, &args);
        console::stderr(diagnostics::Guidance {
            level: "ERROR",
            id: &check.id,
            location: &context.config.commands[name].cwd,
            message: &format!("exited {code}; see original output above"),
            skill: &context.caller.skill(&check.skill),
            rerun: &rerun,
        });
    }
    Ok(code)
}
