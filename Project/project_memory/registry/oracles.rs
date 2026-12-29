use super::source::{Function, Invariant, Source, Sources};
use crate::command_runner::catalog_commands;
use crate::settings_model::project_model::Context;
use crate::settings_model::project_model::{Oracle, Runner};
use crate::structural_lint::architecture;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result, ensure};
use std::collections::{BTreeMap, HashMap, hash_map::Entry};
use std::path::{Path, PathBuf};

type Modules = BTreeMap<PathBuf, Vec<Vec<String>>>;

pub(super) struct Discovery<'a> {
    id: &'a str,
    command: &'a str,
    oracle: &'a Oracle,
    file: PathBuf,
}

pub(super) struct Linked<'a> {
    pub path: &'a Path,
    pub source: &'a Source,
}

pub(super) struct CrateModules<'a> {
    files: &'a [PathBuf],
    walked: HashMap<String, Modules>,
}

impl<'a> CrateModules<'a> {
    pub fn new(files: &'a [PathBuf]) -> Self {
        Self {
            files,
            walked: HashMap::new(),
        }
    }

    fn of(&mut self, context: &Context, command: &str) -> Result<&Modules> {
        let walked = match self.walked.entry(command.to_owned()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let configured = &context.config.commands[command];
                let modules = architecture::cargo_modules(
                    &context.root,
                    self.files,
                    &configured.argv,
                    &configured.cwd,
                )?;
                entry.insert(modules.files)
            }
        };
        Ok(walked)
    }
}

pub(super) fn validate<'a>(
    context: &'a Context,
    invariant: Invariant<'_>,
    source: &Path,
) -> Result<Discovery<'a>> {
    let Invariant { id, function } = invariant;
    let (configured, oracle) = context
        .config
        .oracles
        .get_key_value(id)
        .with_context(|| format!("{id}: configure a test oracle"))?;
    let command = command(context, oracle)?;
    let target_function = oracle.target.rsplit("::").next().unwrap_or("");
    let target_function = target_function.split('[').next().unwrap_or("");
    ensure!(
        target_function == function,
        "{id}: oracle target does not match linked function {function}"
    );
    match oracle.runner {
        Runner::Pytest => {
            let file = oracle.target.split("::").next().unwrap_or("");
            let cwd = fs::relative(&context.root, &context.config.commands[command].cwd)?;
            ensure!(
                crate::system_access::fs_with_context::resolve(&cwd.join(file))? == source,
                "{id}: oracle target does not match linked source"
            );
        }
        Runner::Cargo => {}
    }
    Ok(Discovery {
        id: configured,
        command,
        oracle,
        file: source.strip_prefix(&context.root)?.to_owned(),
    })
}
fn command<'a>(context: &'a Context, oracle: &Oracle) -> Result<&'a str> {
    let check = context
        .config
        .checks
        .iter()
        .find(|c| c.id == oracle.check)
        .context("oracle check is not configured")?;
    check
        .command
        .as_deref()
        .context("oracle check has no command")
}
pub(super) fn discover(context: &Context, discoveries: &[Discovery<'_>]) -> Result<()> {
    let mut pending: Vec<&Discovery<'_>> = discoveries.iter().collect();
    while let Some(&first) = pending.first() {
        let (group, rest): (Vec<&Discovery<'_>>, Vec<&Discovery<'_>>) =
            pending.into_iter().partition(|discovery| {
                discovery.command == first.command && discovery.oracle.runner == first.oracle.runner
            });
        discover_group(context, &group)?;
        pending = rest;
    }
    Ok(())
}
fn discovery_arguments(mut argv: Vec<String>, runner: &Runner, targets: &[&str]) -> Vec<String> {
    match runner {
        Runner::Pytest => {
            argv.extend(["--collect-only".into(), "-q".into()]);
            argv.extend(targets.iter().map(|target| (*target).to_owned()));
        }
        Runner::Cargo => {
            let missing_separator = !argv.iter().any(|arg| arg == "--");
            if missing_separator {
                argv.push("--".into());
            }
            argv.push("--list".into());
        }
    }
    argv
}
fn discover_group(context: &Context, group: &[&Discovery<'_>]) -> Result<()> {
    let Some(first) = group.first() else {
        return Ok(());
    };
    let runner = &first.oracle.runner;
    let targets: Vec<&str> = group
        .iter()
        .map(|each| each.oracle.target.as_str())
        .collect();
    let argv = catalog_commands::argv(context, first.command, &[])?;
    let argv = discovery_arguments(argv, runner, &targets);
    let result = catalog_commands::collect(context, first.command, argv)?;
    let ids: Vec<&str> = group.iter().map(|each| each.id).collect();
    ensure!(
        result.status.success(),
        "{}: test discovery failed: {}",
        ids.join(", "),
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    for discovery in group {
        let target = &discovery.oracle.target;
        let found = match runner {
            Runner::Pytest => stdout
                .lines()
                .any(|line| line == target || line.starts_with(&format!("{target}["))),
            Runner::Cargo => stdout.lines().any(|line| line == format!("{target}: test")),
        };
        ensure!(
            found,
            "{}: test target {target} was not discovered",
            discovery.id
        );
    }
    Ok(())
}

pub(super) fn marked(
    context: &Context,
    id: &str,
    linked: Linked<'_>,
    crates: &mut CrateModules<'_>,
) -> Result<bool> {
    let oracle = context
        .config
        .oracles
        .get(id)
        .with_context(|| format!("{id}: configure a test oracle"))?;
    let target = oracle.target.split('[').next().unwrap_or("");
    Ok(match oracle.runner {
        // DECISION: D238
        Runner::Cargo => {
            let command = command(context, oracle)?;
            let file = linked.path.strip_prefix(&context.root)?;
            let modules = crates.of(context, command)?.get(file).with_context(|| {
                format!(
                    "{id}: no crate root of the manifest that command {command} names reaches {}",
                    file.display()
                )
            })?;
            let marked = linked.source.marked_function(id, at(modules, target));
            marked.is_some_and(Function::tests)
        }
        Runner::Pytest => {
            let function = target.split_once("::").map_or("", |(_, function)| function);
            let marked = linked.source.marked_function(id, |name| name == function);
            marked.is_some()
        }
    })
}

pub(super) fn unshared(
    context: &Context,
    discovery: &Discovery<'_>,
    crates: &mut CrateModules<'_>,
    sources: &mut Sources,
) -> Result<()> {
    let Discovery {
        id,
        command,
        oracle,
        file,
    } = discovery;
    let modules = match oracle.runner {
        Runner::Cargo => crates.of(context, command)?,
        Runner::Pytest => return Ok(()),
    };
    let target = oracle.target.as_str();
    let reaching = modules.iter().filter(|(other, modules)| {
        let enclosing = modules
            .iter()
            .any(|module| target.starts_with(&qualified(module, "")));
        *other != file && enclosing
    });
    for (other, modules) in reaching {
        let source = sources.inspect(&context.root.join(other))?;
        let shared = source.is_some_and(|source| source.has_test(at(modules, target)));
        ensure!(
            !shared,
            "{id}: {} holds another test at the path {target}, so discovery cannot tell which of them runs; rename one of them",
            other.display()
        );
    }
    Ok(())
}

fn at(modules: &[Vec<String>], target: &str) -> impl Fn(&str) -> bool {
    move |name| {
        modules
            .iter()
            .any(|module| qualified(module, name) == target)
    }
}

fn qualified(module: &[String], name: &str) -> String {
    let path: Vec<&str> = module.iter().map(String::as_str).chain([name]).collect();
    path.join("::")
}
