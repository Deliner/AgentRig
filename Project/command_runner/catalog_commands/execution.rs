use super::arguments::access;
use super::arguments::argv;
use super::denial;
use super::denial::{Denial, Requester};
use super::summary;
use crate::command_runner::jobs::{self, Capture};
use crate::command_runner::sandbox::{self, Sandboxing, tracked};
use crate::settings_model::project_model::Access;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::{path::PathBuf, process::Output};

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
pub(super) fn failed(code: i32, denial: &Denial) -> Option<String> {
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

pub fn collect(context: &Context, name: &str, argv: Vec<String>) -> Result<Output> {
    execute(context, name, argv, Capture::Collect)
}

pub fn output(context: &Context, argv: &[String]) -> Result<Output> {
    let options = Sandboxing {
        cargo_target: context.cargo_target.as_deref(),
        ..Sandboxing::collecting_unconfined(&context.root, &context.config.rust.rustflags)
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
        interruption: requester.interruption(),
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

pub(super) fn sandboxing<'a>(
    context: &'a Context,
    access: Access,
    denial: &'a Denial,
) -> Sandboxing<'a> {
    Sandboxing {
        access,
        capture: Capture::Stream,
        interruption: Requester::Agent.interruption(),
        cargo_target: None,
        rustflags: &context.config.rust.rustflags,
        denied: denial.paths(),
        listed: denial.listed(),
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
