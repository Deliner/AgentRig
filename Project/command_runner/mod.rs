// DECISION: D005
mod denial;
// DECISION: D107 allow-justification
#[expect(unsafe_code)]
mod jobs;
mod sandbox;
mod summary;
#[cfg(test)]
mod tests;
mod tool_registry;
mod writes;
pub use jobs::{
    Capture, Command as JobCommand, clean_jobs, cli as run_job_command,
    directory as jobs_directory, finished as finished_runs, list as list_jobs, owner as job_owner,
    streamed,
};
pub use sandbox::{CATALOG_ROOT, Sandboxing, available as sandbox_available, catalog_run, tracked};
pub use tool_registry::{PlacementSource, check_placement, list as list_tools};
pub use writes::declared_writes;

use crate::shared::console;
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::Context;
use crate::shared::project_model::{Access, Arguments, Command, Program};
use anyhow::{Context as _, Result, bail, ensure};
use denial::{Denial, Requester};
use std::{collections::BTreeMap, path::PathBuf, process::Output};

pub fn argv(context: &Context, name: &str, extra: &[String]) -> Result<Vec<String>> {
    let command = context
        .config
        .commands
        .get(name)
        .with_context(|| format!("unknown command {name}"))?;
    accepted(name, command.accepts_args, extra)?;
    let argv: Vec<_> = command.argv.iter().chain(extra).cloned().collect();
    ensure!(!argv.is_empty(), "command {name} needs argv");
    permitted(name, &command.programs, &argv)?;
    Ok(argv)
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
fn access(command: &Command, argv: &[String]) -> Access {
    let program = argv.first().and_then(|name| command.programs.get(name));
    program
        .and_then(|program| program.access)
        .unwrap_or(command.access)
}
// DECISION: D252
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
pub fn run(context: &Context, name: &str, extra: &[String]) -> Result<i32> {
    reported(context, name, extra, Requester::Rig)
}
// DECISION: D254
pub fn requested(context: &Context, name: &str, extra: &[String]) -> Result<i32> {
    reported(context, name, extra, Requester::Agent)
}
fn reported(context: &Context, name: &str, extra: &[String], requester: Requester) -> Result<i32> {
    let argv = argv(context, name, extra)?;
    let views = context.config.commands[name].output.as_ref();
    let summarized = views.is_some();
    let capture = if summarized {
        Capture::Collect
    } else {
        Capture::Stream
    };
    let order = Order {
        name,
        argv,
        capture,
        requester,
    };
    match logged(context, order) {
        Ok(logged) => {
            let code = jobs::exit_code(&logged.output);
            if let Some(views) = views {
                summary::print(name, views, &logged.output, logged.log.as_deref());
            }
            // DECISION: D254
            if let Some(explanation) = failed(code, &logged.denial) {
                console::stderr(explanation);
            }
            Ok(code)
        }
        Err(error) => {
            console::stderr(format!("{error:#}"));
            Ok(127)
        }
    }
}
// DECISION: D254
fn failed(code: i32, denial: &Denial) -> Option<String> {
    let failed = code != 0;
    failed.then(|| denial.explanation()).flatten()
}
pub fn execute(
    context: &Context,
    name: &str,
    argv: Vec<String>,
    capture: Capture,
) -> Result<Output> {
    let order = Order {
        name,
        argv,
        capture,
        requester: Requester::Rig,
    };
    logged(context, order).map(|logged| logged.output)
}
pub fn output(context: &Context, argv: &[String]) -> Result<Output> {
    let options = Sandboxing {
        access: Access::Unconfined,
        capture: Capture::Collect,
        cargo_target: context.cargo_target.as_deref(),
        rustflags: &context.config.rust.rustflags,
        denied: &[],
        project: &context.root,
    };
    tracked(&context.root, argv, options, None)
}
struct Order<'a> {
    name: &'a str,
    argv: Vec<String>,
    capture: Capture,
    requester: Requester,
}
struct Logged {
    output: Output,
    log: Option<PathBuf>,
    denial: Denial,
}
fn logged(context: &Context, order: Order<'_>) -> Result<Logged> {
    let Order {
        name,
        argv,
        capture,
        requester,
    } = order;
    let spec = &context.config.commands[name];
    let cwd = fs::relative(&context.root, &spec.cwd)?;
    let access = access(spec, &argv);
    let run = denial::Run {
        name,
        argv: &argv,
        access,
    };
    let denial = denial::of(context, &run, requester)?;
    let options = Sandboxing {
        capture,
        cargo_target: context.cargo_target.as_deref(),
        ..sandboxing(context, access, &denial)
    };
    let launch = jobs::Launch {
        command: name,
        cwd: &cwd,
        argv: &argv,
        access,
        lifetime: spec.lifetime,
    };
    let journaled = journaled(context, &launch, options)?;
    Ok(Logged {
        output: journaled.output,
        log: journaled.log,
        denial,
    })
}
fn sandboxing<'a>(context: &'a Context, access: Access, denial: &'a Denial) -> Sandboxing<'a> {
    Sandboxing {
        access,
        capture: Capture::Stream,
        cargo_target: None,
        rustflags: &context.config.rust.rustflags,
        denied: denial.paths(),
        project: &context.root,
    }
}
struct Journaled {
    output: Output,
    log: Option<PathBuf>,
}
fn journaled(
    context: &Context,
    launch: &jobs::Launch<'_>,
    options: Sandboxing<'_>,
) -> Result<Journaled> {
    let mut job = match jobs::Job::create(context, launch) {
        Ok(job) => job,
        // DECISION: D193
        Err(refusal) => {
            let confined = sandbox::confined(launch.cwd, launch.argv, options)?;
            let output = confined.ok_or(refusal)?;
            return Ok(Journaled { output, log: None });
        }
    };
    let result = tracked(launch.cwd, launch.argv, options, Some(&mut job));
    let code = result.as_ref().map(jobs::exit_code).unwrap_or(127);
    job.finish(
        code,
        result.as_ref().err().map(|error| format!("{error:#}")),
    )?;
    let log = Some(job.directory().to_owned());
    result.map(|output| Journaled { output, log })
}
pub fn report(context: &Context) -> Result<()> {
    jobs::print_report(&context.runtime)
}
pub fn background(context: &Context, args: &[String]) -> Result<i32> {
    let (name, extra) = args
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("job-start COMMAND [-- ARGS]"))?;
    let extra = extra.trim_prefix(&["--".into()]);
    let argv = argv(context, name, extra)?;
    let spec = &context.config.commands[name];
    let cwd = fs::relative(&context.root, &spec.cwd)?;
    let job = jobs::Job::create(
        context,
        &jobs::Launch {
            command: name,
            cwd: &cwd,
            argv: &argv,
            access: access(spec, &argv),
            lifetime: spec.lifetime,
        },
    )?;
    let id = job.launch(&std::env::current_exe()?)?;
    console::stdout(serde_json::json!({"run_id": id}));
    Ok(0)
}
pub fn background_run(context: &Context, args: &[String]) -> Result<i32> {
    ensure!(args.len() == 1, "_job-run RUN_ID");
    let runtime = context.runtime.clone();
    let mut job = jobs::Job::adopt(&runtime, &args[0])?;
    let record = job.record();
    let (cwd, argv, access) = (record.cwd.clone(), record.argv.clone(), record.access);
    // DECISION: D252
    let run = denial::Run {
        name: &record.command.clone(),
        argv: &argv,
        access,
    };
    let result = denial::of(context, &run, Requester::Agent).and_then(|denial| {
        let options = sandboxing(context, access, &denial);
        let output = tracked(&cwd, &argv, options, Some(&mut job))?;
        Ok(Finished {
            code: jobs::exit_code(&output),
            denial,
        })
    });
    let code = result.as_ref().map_or(127, |finished| finished.code);
    let explained = match &result {
        Ok(finished) => failed(code, &finished.denial),
        Err(error) => Some(format!("{error:#}")),
    };
    job.finish(code, explained)?;
    result.map(|_| code)
}
struct Finished {
    code: i32,
    denial: Denial,
}
