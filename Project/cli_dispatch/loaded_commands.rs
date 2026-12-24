use super::catalog_run::run_command;
use super::commands::{Configured, Runner};
use crate::command_runner::{catalog_commands, jobs, tool_registry};
use crate::project_memory::{Catalog, Ledger, Request};
use crate::settings_model::project_model::{CheckKind, Context, Mode};
use crate::system_access::console;
use crate::system_access::program_options::forwarded;
use crate::{change_delivery, project_memory, project_setup};
use anyhow::Result;

pub(super) fn run_runner(context: &Context, command: Runner, args: &[String]) -> Result<i32> {
    match command {
        Runner::JobStart => catalog_commands::background(context, args),
        Runner::JobRun => catalog_commands::background_run(context, args),
        Runner::Jobs(job) => jobs::cli(context, job, args),
    }
}

pub(super) fn configured_command(
    context: &Context,
    command: Configured,
    args: &[String],
) -> Result<i32> {
    match command {
        Configured::Doctor => project_setup::doctor(context),
        Configured::RuntimeAdd => project_setup::runtime_add(context),
        Configured::ConfigCheck => project_setup::config_check(context),
        Configured::FeatureStart => change_delivery::feature_start(context, &args[0]),
        Configured::FeatureMerge => change_delivery::feature_merge(context),
        Configured::FeaturePush => change_delivery::feature_push(context),
        Configured::StateReset => change_delivery::reset_state(context),
        Configured::Approve => change_delivery::approve(context, project_setup::renewal(context)?),
        Configured::ProposePin => change_delivery::propose_pin(context, &args[0]),
        Configured::Master => change_delivery::switch_mode(context, Mode::Master),
        Configured::Slave => change_delivery::switch_mode(context, Mode::Slave),
        Configured::Resume => {
            project_memory::resume(context)?;
            Ok(0)
        }
        Configured::Decision => print_record(context, Catalog::Decisions, &args[0]),
        Configured::Invariant => print_record(context, Catalog::Invariants, &args[0]),
        Configured::Ledger => ledger(context, args),
        Configured::Commands => {
            tool_registry::list(context)?;
            Ok(0)
        }
        Configured::Run => run_command(context, args),
        Configured::Report => {
            catalog_commands::report(context)?;
            project_memory::report_checks(context)?;
            Ok(0)
        }
    }
}

fn ledger(context: &Context, args: &[String]) -> Result<i32> {
    let request = Request::parse(&context.config.key, forwarded(args))?;
    let outcome = project_memory::queue(context, &request)?;
    console::stdout(outcome.report());
    match outcome.ledger() {
        Ledger::Changed => checked(context),
        Ledger::Unchanged => Ok(0),
    }
}

fn checked(context: &Context) -> Result<i32> {
    let mut checks = context.config.checks.iter();
    let ledger = checks.find(|check| match check.kind {
        CheckKind::Ledger => true,
        CheckKind::Command | CheckKind::Lint | CheckKind::Tools => false,
    });
    let Some(check) = ledger else {
        return Ok(0);
    };
    let only = ["--only".to_owned(), check.id.clone()];
    change_delivery::check_selected(&context.root, change_delivery::check_arguments(&only)?)
}

fn print_record(context: &Context, catalog: Catalog, id: &str) -> Result<i32> {
    console::stdout(project_memory::shown(context, catalog, id)?);
    Ok(0)
}
