use super::cleanup;
use super::observation::list;
use super::observation::status;
use super::stop;
use super::stored_jobs;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use anyhow::Result;
use serde_json::json;

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Command {
    List,
    Status,
    Logs,
    Stop,
    Cleanup,
}

pub fn cli(context: &Context, command: Command, args: &[String]) -> Result<i32> {
    let runtime = &context.runtime;
    let value = match command {
        Command::Cleanup => return cleanup_cli(context, args),
        Command::List => {
            anyhow::ensure!(args.is_empty(), "jobs takes no arguments");
            json!(list(runtime)?)
        }
        Command::Status => {
            anyhow::ensure!(args.len() == 1, "job-status RUN_ID");
            status(runtime, &args[0])?
        }
        Command::Logs => {
            anyhow::ensure!(args.len() == 1, "job-logs RUN_ID");
            stored_jobs::read_logs(runtime, &args[0])?
        }
        Command::Stop => {
            anyhow::ensure!(args.len() == 1, "job-stop RUN_ID");
            stop::run(context, &args[0])?;
            status(runtime, &args[0])?
        }
    };
    console::stdout(value);
    Ok(0)
}

fn cleanup_cli(context: &Context, args: &[String]) -> Result<i32> {
    let branch = match args {
        [] => None,
        [flag, branch] if flag == "--branch" => Some(branch.as_str()),
        _ => anyhow::bail!("job-cleanup [--branch BRANCH]"),
    };
    let result = cleanup::run(context, branch)?;
    let failed = result["errors"]
        .as_array()
        .is_some_and(|errors| !errors.is_empty());
    console::stdout(result);
    Ok(i32::from(failed))
}
