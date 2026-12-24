use crate::command_runner::{catalog_commands, tool_registry};
use crate::settings_model::project_model::Context;
use crate::settings_model::project_model::{Check, CheckKind};
use crate::structural_lint::clippy::Clippy;
use crate::structural_lint::reporting;
use crate::structural_lint::rule_evaluation::Location;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::path::Path;

pub(super) struct CheckRun<'a> {
    pub(super) root: &'a Path,
    pub(super) revision: Option<&'a str>,
    pub(super) targets: &'a [String],
}
pub(super) struct Outcome {
    pub(super) code: i32,
    pub(super) broken: bool,
}

fn run_check(context: &Context, source: CheckRun<'_>, check: &Check, rerun: &str) -> Result<i32> {
    match check.kind {
        CheckKind::Command => {
            let command = check
                .command
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("command check without a command"))?;
            catalog_commands::run(context, command, source.targets)
        }
        CheckKind::Lint => {
            let config = fs::relative(&context.root, &context.config.paths.lint)?;
            let location = Location {
                root: &context.root,
                config: &config,
            };
            // DECISION: D239
            let configured = context.config.rust.manifest.as_deref();
            let resolve = |path| fs::relative(&context.root, path);
            let manifest = configured.map(resolve).transpose()?;
            let launch = |argv: &[String]| catalog_commands::output(context, argv);
            let clippy = manifest.as_deref().map(|manifest| Clippy {
                manifest,
                skills: Path::new(&context.config.paths.skills),
                launch: &launch,
            });
            reporting::check(location, &context.caller, rerun, clippy)
        }
        CheckKind::Ledger => {
            crate::project_memory::check_with_history(context, source.root, source.revision)
        }
        CheckKind::Tools => {
            let tree = tool_registry::PlacementSource {
                repository: source.root,
                exported_revision: source.revision,
            };
            tool_registry::check_placement(context, tree, check, rerun)
        }
    }
}
pub(super) fn checked(
    context: &Context,
    source: CheckRun<'_>,
    check: &Check,
    rerun: &str,
) -> Outcome {
    let result = run_check(context, source, check, rerun);
    let (code, message, broken) = match result {
        Ok(code) => (
            code,
            format!("exited {code}; see original output above"),
            false,
        ),
        Err(error) => (2, format!("{error:#}"), true),
    };
    let failed = code != 0;
    if failed {
        let advisory = check.warning && !broken;
        let level = if advisory { "WARNING" } else { "ERROR" };
        console::stderr(crate::settings_model::diagnostics::guidance::Guidance {
            level,
            id: &check.id,
            location: &check.include.join(", "),
            message: &message,
            skill: &context.caller.skill(&check.skill),
            rerun,
        });
    }
    Outcome { code, broken }
}
