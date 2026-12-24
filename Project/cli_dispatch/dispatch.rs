use super::commands::{Command, validate_arguments};
use super::loaded_commands::{configured_command, run_runner};
use crate::project_config::settings_load::{load, load_adopting};
use crate::settings_model::diagnostics::{guidance::skills_directory, named_skills};
use crate::system_access::console;
use crate::system_access::program_options::forwarded;
use crate::{agent_hooks, change_delivery, project_setup};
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
        Command::Sync => {
            refuse_arguments("sync", args)?;
            project_setup::sync(&load_adopting(root)?)
        }
        Command::Runner(runner) => run_runner(&load(root)?, runner, args),
        Command::Configured(configured) => {
            validate_arguments(configured, args)?;
            configured_command(&load(root)?, configured, args)
        }
    }
}
// DECISION: D247
// DECISION: D293
fn print_skill(root: &Path, args: &[String]) -> Result<i32> {
    let [name] = args else {
        bail!("usage: skill NAME");
    };
    console::stdout(named_skills::skill_text(&skills_directory(root), name)?);
    Ok(0)
}
fn refuse_arguments(command: &str, args: &[String]) -> Result<()> {
    let unexpected = !args.is_empty();
    if unexpected {
        bail!("{command} takes no arguments");
    }
    Ok(())
}
fn guard_commit(root: &Path, args: &[String]) -> Result<i32> {
    refuse_arguments("guard-commit", args)?;
    let context = load(root)?;
    // DECISION: D250
    match change_delivery::guard_commit(&context)? {
        // DECISION: D264
        change_delivery::Guarded::Exited(0) => project_setup::guard_generated(&context, load),
        change_delivery::Guarded::Exited(code) => Ok(code),
        change_delivery::Guarded::Unapproved(reasons) => {
            let proposed = named_skills::proposal(&context.protection_skill());
            console::stderr(format!(
                "AgentRig refused this commit: {reasons}.\n\n{proposed}"
            ));
            Ok(1)
        }
    }
}
