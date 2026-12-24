// DECISION: D005
use super::reassessment::stated_reassessment;
use crate::change_delivery;
use crate::command_runner::catalog_commands;
use crate::project_memory;
use crate::settings_model::diagnostics::named_skills::{named_skill, proposal};
use crate::settings_model::paths::literal;
use crate::settings_model::project_model::{Context, RigCommand, Target, rig_command};
use crate::system_access::fs_with_context as fs;
use crate::system_access::fs_with_context::resolve;
use crate::system_access::program_options::forwarded;
use anyhow::{Result, bail, ensure};
use serde_json::Value;
use std::path::{Path, PathBuf};

// DECISION: D213
const GIT_TREE: [&str; 4] = ["rm", "mv", "restore", "checkout"];
// DECISION: D201
const QUOTED_SUBSTITUTIONS: [&[char]; 3] = [&['\u{60}'], &['$', '('], &['$', '{', '(']];
const LISTING: RigCommand = RigCommand {
    name: "--list",
    target: Target::Runtime("--list"),
    forwards: false,
    purpose: "List the just recipes",
};

enum Role {
    StartEscape,
    InQuote(char),
    OpenQuote,
    Control,
    Plain,
}
// DECISION: D201
fn role(quote: Option<char>, ch: char) -> Role {
    let escape_start = ch == '\\' && quote != Some('\'');
    let quote_start = ch == '\'' || ch == '"';
    let shell_control = ";|&<>(\n\u{60}".contains(ch);
    if escape_start {
        Role::StartEscape
    } else if let Some(q) = quote {
        Role::InQuote(q)
    } else if quote_start {
        Role::OpenQuote
    } else if shell_control {
        Role::Control
    } else {
        Role::Plain
    }
}
// DECISION: D015
fn outer_control(command: &str) -> bool {
    let chars: Vec<char> = command.chars().collect();
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in chars.iter().copied().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        match role(quote, ch) {
            Role::StartEscape => escaped = true,
            Role::InQuote(q) => {
                let quote_end = ch == q;
                let rest = &chars[index..];
                let substitutes = QUOTED_SUBSTITUTIONS
                    .iter()
                    .any(|opening| rest.starts_with(opening));
                let quoted_substitution = q == '"' && substitutes;
                if quote_end {
                    quote = None;
                } else if quoted_substitution {
                    return true;
                }
            }
            Role::OpenQuote => quote = Some(ch),
            Role::Control => return true,
            Role::Plain => {}
        }
    }
    quote.is_some() || escaped
}
pub fn command(event: &Value) -> Option<&str> {
    ["cmd", "command"]
        .iter()
        .find_map(|key| event["tool_input"][key].as_str())
}
pub fn words(command: &str) -> Result<Vec<String>> {
    let has_outer_control = outer_control(command);
    if has_outer_control {
        bail!(
            "Agent shell commands must be one top-level just invocation; quote any character the shell would read as control, substitution or a glob qualifier."
        );
    }
    Ok(shell_words::split(command)?)
}
// DECISION: D201
pub fn arguments(command: Option<&str>) -> Result<Vec<String>> {
    let command =
        command.ok_or_else(|| anyhow::anyhow!("one top-level just invocation is required"))?;
    let argv = words(command)?;
    let named_just = argv.first().is_some_and(|program| program == "just");
    ensure!(
        named_just,
        "Direct shell commands are disabled; run a recipe from just --list by the name just, not by a path."
    );
    Ok(argv)
}

// DECISION: D047
fn enters_check(argv: &[String]) -> bool {
    let recipe = argv.get(1).is_some_and(|arg| arg == "check");
    let words: Vec<String> = argv.iter().flat_map(|word| nested_words(word)).collect();
    let git = words.iter().position(|word| {
        Path::new(word)
            .file_name()
            .is_some_and(|name| name == "git")
    });
    let commit = git.is_some_and(|start| words[start..].iter().any(|word| word == "commit"));
    recipe || commit
}

// DECISION: D275
fn nested_words(word: &str) -> Vec<String> {
    shell_words::split(word).unwrap_or_else(|_| {
        let parts = word.split(|part: char| part.is_whitespace() || matches!(part, '\'' | '"'));
        parts.map(str::to_owned).collect()
    })
}

pub struct Inspection {
    pub check: bool,
    pub written: Vec<PathBuf>,
    pub queued: Vec<PathBuf>,
    pub named: Vec<PathBuf>,
    pub report: Option<Report>,
}
// DECISION: D247
// DECISION: D251
pub enum Report {
    Reading(PathBuf),
    Record(String),
    Reassessment,
}
enum Call<'a> {
    Catalog {
        name: &'a str,
        args: &'a [String],
    },
    Runtime {
        command: &'static str,
        args: &'a [String],
    },
}

// DECISION: D201
pub fn inspect(context: &Context, argv: &[String]) -> Result<Inspection> {
    let mut reported = None;
    let mut queued = Vec::new();
    let catalog = match call(argv)? {
        Call::Catalog { name, args } => {
            installing(context, name, args)?;
            Some((name, catalog_commands::argv(context, name, args)?))
        }
        Call::Runtime { command, args } => {
            runtime_arguments(command, args)?;
            reported = report(context, command, args)?;
            queued = queue_writes(context, command, args)?;
            None
        }
    };
    let written = catalog
        .as_ref()
        .map(|(name, argv)| written(context, name, argv))
        .unwrap_or_default();
    let named = catalog
        .as_ref()
        .filter(|(name, _)| {
            let spec = context.config.commands.get(*name);
            spec.is_some_and(|spec| spec.access.project())
        })
        .map(|(_, command)| named(&context.root, command))
        .transpose()?
        .unwrap_or_default();
    Ok(Inspection {
        check: enters_check(argv),
        written,
        queued,
        named,
        report: reported,
    })
}
// DECISION: D247
// DECISION: D251
fn report(context: &Context, command: &str, args: &[String]) -> Result<Option<Report>> {
    match command {
        "skill" => Ok(read_skill(context, args)?.map(Report::Reading)),
        "decision" | "invariant" => Ok(read_record(context, command, args)?.map(Report::Record)),
        "reassess" => Ok(Some(Report::Reassessment)),
        _ => Ok(None),
    }
}
// DECISION: D196
fn queue_writes(context: &Context, command: &str, args: &[String]) -> Result<Vec<PathBuf>> {
    let unqueued = command != "ledger";
    if unqueued {
        return Ok(Vec::new());
    }
    let request = project_memory::Request::parse(&context.config.key, forwarded(args))?;
    project_memory::queue_writes(context, &request)
}
// DECISION: D247
fn read_skill(context: &Context, args: &[String]) -> Result<Option<PathBuf>> {
    let [name] = args else {
        return Ok(None);
    };
    named_skill(
        &fs::relative(&context.root, &context.config.paths.skills)?,
        name,
    )
}
// DECISION: D281
fn read_record(context: &Context, command: &str, args: &[String]) -> Result<Option<String>> {
    let [id] = args else {
        return Ok(None);
    };
    let prefix = command.get(..1).map(str::to_ascii_uppercase);
    let named = prefix.is_some_and(|prefix| id.starts_with(&prefix));
    let recorded = named && project_memory::live_numbers(context)?.contains(id);
    Ok(recorded.then(|| id.clone()))
}
// DECISION: D218
// DECISION: D293
fn installing(context: &Context, name: &str, args: &[String]) -> Result<()> {
    let installer = context.config.git.install.as_deref() == Some(name);
    let revision = installer && !args.is_empty();
    if revision {
        let proposed = proposal(&context.protection_skill());
        bail!(
            "AgentRig refused this call: only the user's approval installs a runtime revision other than the pinned one, so an agent never runs `{name}` with arguments. Prepare the pin with the propose-pin command and ask the user to type `! just approve`.\n\n{proposed}"
        );
    }
    Ok(())
}
// DECISION: D213
fn named(root: &Path, command: &[String]) -> Result<Vec<PathBuf>> {
    let Some((program, words)) = command.split_first() else {
        return Ok(Vec::new());
    };
    let git = Path::new(program)
        .file_name()
        .is_some_and(|name| name == "git");
    let operands: &[String] = if git {
        match words.split_first() {
            Some((subcommand, rest)) if GIT_TREE.contains(&subcommand.as_str()) => rest,
            _ => &[],
        }
    } else {
        words
    };
    let words = operands.iter().flat_map(|word| {
        let value = word.split_once('=').map(|(_, value)| value);
        std::iter::once(word.as_str()).chain(value)
    });
    let mut named = Vec::new();
    for word in words {
        let path = resolve(&root.join(literal(word))).map_err(|error| {
            anyhow::anyhow!("AgentRig refused this call: `{word}` cannot be checked against the protected enforcement files: {error:#}")
        })?;
        named.extend(path.strip_prefix(root).ok().map(Path::to_owned));
    }
    Ok(named)
}
fn call(argv: &[String]) -> Result<Call<'_>> {
    let (name, extra) = argv
        .get(1..)
        .and_then(|words| words.split_first())
        .ok_or_else(|| anyhow::anyhow!("name one recipe from just --list"))?;
    let listing = name == "--list";
    let rig = if listing {
        Some(&LISTING)
    } else {
        rig_command(name)
    };
    let Some(rig) = rig else {
        return Ok(Call::Catalog {
            name,
            args: forwarded(extra),
        });
    };
    ensure!(
        rig.forwards || extra.is_empty(),
        "one Just recipe is required; `just {name}` takes no arguments, and Just would run a further word as another recipe"
    );
    match rig.target {
        Target::Catalog => Ok(Call::Catalog {
            name,
            args: forwarded(extra),
        }),
        Target::Runtime(command) => runtime_call(command, extra),
    }
}
fn runtime_call<'a>(command: &'static str, extra: &'a [String]) -> Result<Call<'a>> {
    match command {
        "run" | "job-start" => {
            let (name, args) = extra
                .split_first()
                .ok_or_else(|| anyhow::anyhow!("just {command} requires a catalog command"))?;
            Ok(Call::Catalog {
                name,
                args: forwarded(args),
            })
        }
        _ => Ok(Call::Runtime {
            command,
            args: extra,
        }),
    }
}
fn runtime_arguments(command: &str, args: &[String]) -> Result<()> {
    match command {
        "check" => {
            change_delivery::check_arguments(forwarded(args))?;
        }
        "feature-start" => {
            ensure!(forwarded(args).len() == 1, "feature-start NAME");
        }
        // DECISION: D251
        "reassess" => stated_reassessment(forwarded(args))?,
        // DECISION: D213
        "approve" => bail!(
            "AgentRig refused this call: `just approve` is the user's confirmation of a proposed change of enforcement files, so an agent never runs it; ask the user to type `! just approve` in Claude Code or to run it in a terminal."
        ),
        // DECISION: D246
        "master" | "slave" => bail!(
            "AgentRig refused this call: only the user switches the mode with `just {command}`, so an agent never runs it."
        ),
        _ => {}
    }
    Ok(())
}

// DECISION: D254
fn written(context: &Context, name: &str, argv: &[String]) -> Vec<PathBuf> {
    let command = context.config.commands.get(name);
    command
        .map(|command| catalog_commands::declared_writes(context, command, argv))
        .unwrap_or_default()
}
