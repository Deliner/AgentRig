use super::branch_moves;
use crate::settings_model::project_model::Context;
use crate::settings_model::project_model::{Access, Arguments, Command, Program, rig_command};
use anyhow::{Context as _, Error, Result, bail, ensure};
use std::collections::BTreeMap;

pub fn argv(context: &Context, name: &str, extra: &[String]) -> Result<Vec<String>> {
    let command = context
        .config
        .commands
        .get(name)
        .with_context(|| unconfigured(name))?;
    accepted(name, command.accepts_args, extra)?;
    let argv: Vec<_> = command.argv.iter().chain(extra).cloned().collect();
    ensure!(!argv.is_empty(), "command {name} needs argv");
    permitted(name, &command.programs, &argv)
        .and_then(|()| branch_moves::refused(name, access(command, &argv), &argv))
        .map_err(|refusal| offered(context, &argv, refusal))?;
    Ok(argv)
}

// DECISION: D266
fn offered(context: &Context, argv: &[String], refusal: Error) -> Error {
    let other = argv[0] != "git";
    if other {
        return refusal;
    }
    let proposal = context.git_operation();
    anyhow::anyhow!(
        "{refusal}. The user may allow this operation once: write git's arguments as a JSON list to {proposal} and ask the user to type `! just approve`"
    )
}

// DECISION: D262
fn unconfigured(name: &str) -> String {
    match rig_command(name) {
        Some(rig) => format!(
            "this project configures no `{name}` command; declare under `{name}` in .agentrig/commands.yaml what it runs: {}",
            rig.purpose
        ),
        None => format!("unknown command {name}"),
    }
}

// DECISION: D202
fn accepted(name: &str, arguments: Arguments, extra: &[String]) -> Result<()> {
    match arguments {
        Arguments::None => ensure!(extra.is_empty(), "command {name} does not accept arguments"),
        Arguments::Operands => {
            if let Some(option) = extra.iter().find(|word| word.starts_with('-')) {
                bail!(
                    "command {name} takes only names and paths; its program would read {option} as its own option"
                );
            }
        }
        Arguments::Any => {}
    }
    Ok(())
}

// DECISION: D203
pub(super) fn access(command: &Command, argv: &[String]) -> Access {
    let program = argv.first().and_then(|name| command.programs.get(name));
    program
        .and_then(|program| program.access)
        .unwrap_or(command.access)
}

// DECISION: D288
fn permitted(name: &str, programs: &BTreeMap<String, Program>, argv: &[String]) -> Result<()> {
    let Some(program) = programs.get(&argv[0]) else {
        return Ok(());
    };
    let subcommand = argv.get(1).map_or("", String::as_str);
    let listed =
        program.subcommands.is_empty() || program.subcommands.iter().any(|item| item == subcommand);
    ensure!(
        listed,
        "{name} runs {} only with: {}",
        argv[0],
        program.subcommands.join(", ")
    );
    let denied = argv[1..]
        .iter()
        .find(|arg| program.deny.iter().any(|flag| flag.denies(arg)));
    if let Some(arg) = denied {
        bail!("{name} does not run {} with {arg}", argv[0]);
    }
    Ok(())
}
