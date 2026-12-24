use super::arguments::access;
use super::arguments::argv;
use super::denial;
use super::denial::{Denial, Requester};
use super::execution::failed;
use super::execution::sandboxing;
use crate::command_runner::jobs::{self};
use crate::command_runner::sandbox::tracked;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use anyhow::{Result, ensure};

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
    // DECISION: D288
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
