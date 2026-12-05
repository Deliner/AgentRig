use super::catalog_run::run_command;
use super::commands::{Configured, Runner};
use crate::shared::project_model::{Context, Mode};
use crate::{change_delivery, command_runner, project_memory, project_setup};
use anyhow::Result;

pub(super) fn run_runner(context: &Context, command: Runner, args: &[String]) -> Result<i32> {
    match command {
        Runner::JobStart => command_runner::background(context, args),
        Runner::JobRun => command_runner::background_run(context, args),
        Runner::Jobs(job) => command_runner::run_job_command(&context.runtime, job, args),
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
