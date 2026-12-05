use crate::shared::project_model::Context;
use crate::{
    command_runner::catalog_commands,
    shared::{
        console,
        diagnostics::{guidance::Guidance, rerun_command::rerun},
        shared_options::forwarded,
    },
};
use anyhow::Result;

pub fn run_command(context: &Context, args: &[String]) -> Result<i32> {
    let (name, extra) = args
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("run COMMAND [-- ARGS]"))?;
    let extra = forwarded(extra);
    // DECISION: D254
    let code = catalog_commands::requested(context, name, extra)?;
    let failed = code != 0;
    let check = context
        .config
        .checks
        .iter()
        .find(|check| check.command.as_deref() == Some(name));
    if let Some(check) = check.filter(|_| failed) {
        let mut args = vec!["run".into(), name.into(), "--".into()];
        args.extend_from_slice(extra);
        console::stderr(Guidance {
            level: "ERROR",
            id: &check.id,
            location: &context.config.commands[name].cwd,
            message: &format!("exited {code}; see original output above"),
            skill: &context.caller.skill(&check.skill),
            rerun: &rerun(&context.root, &args),
        });
    }
    Ok(code)
}
