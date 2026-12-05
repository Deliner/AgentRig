// DECISION: D262
use super::tool_files::{location, tools};
use crate::shared::console;
use crate::shared::paths::globs;
use crate::shared::project_model::{Command, Context, RIG_GROUPS, RigCommand, Target};
use crate::structural_lint::architecture::Rooted;
use anyhow::Result;
use std::path::Path;

pub fn list(context: &Context) -> Result<()> {
    let files = crate::shared::vcs::Repository::new(&context.root).working_files()?;
    let tools = tools(context, &files)?;
    console::stdout("Rig commands:");
    for command in RIG_GROUPS.iter().flat_map(|group| group.commands) {
        supplied(context, command, &tools);
    }
    console::stdout("Project commands:");
    for (name, command) in context.config.project_commands() {
        let entry = Entry {
            invocation: format!("just {name}{}", parameters(command)),
            purpose: &command.purpose,
            name,
            command,
        };
        declared(context, &entry, &tools);
    }
    let entries = globs(&context.config.tools.entries)?;
    for path in tools.iter().filter(|path| entries.is_match(path)) {
        console::stdout(role(context, path));
    }
    removed(context);
    Ok(())
}
fn supplied(context: &Context, rig: &RigCommand, tools: &[String]) {
    let name = rig.name;
    let configured = context.config.commands.get(name);
    match (rig.target, configured) {
        (Target::Catalog, Some(command)) => {
            let entry = Entry {
                invocation: format!("just {name}{}", parameters(command)),
                purpose: purpose_of(rig, command),
                name,
                command,
            };
            declared(context, &entry, tools);
        }
        (Target::Catalog, None) => {
            console::stdout(format!("{name}: {}", rig.purpose));
            console::stdout("  not configured; declare it in .agentrig/commands.yaml");
        }
        (Target::Runtime(_), _) => {
            let takes = forwarded(rig);
            console::stdout(format!("{name}: {}", rig.purpose));
            console::stdout(format!("  just {name}{takes}"));
        }
    }
}
// DECISION: D269
pub fn announced(context: &Context) -> String {
    let rig = RIG_GROUPS.iter().flat_map(|group| group.commands);
    let rig = rig.map(|rig| offered(context, rig));
    let project = context.config.announced_commands().map(|(name, command)| {
        let takes = parameters(command);
        format!("- `just {name}{takes}`: {}", command.purpose)
    });
    let lines: Vec<String> = rig.chain(project).collect();
    let lines = lines.join("\n");
    format!(
        "The commands of the rig and those this project puts into every context; `just list` shows all:\n{lines}"
    )
}
// DECISION: D269
fn offered(context: &Context, rig: &RigCommand) -> String {
    let RigCommand { name, purpose, .. } = rig;
    match (rig.target, context.config.commands.get(*name)) {
        (Target::Catalog, Some(command)) => {
            let takes = parameters(command);
            let purpose = purpose_of(rig, command);
            format!("- `just {name}{takes}`: {purpose}")
        }
        (Target::Catalog, None) => format!("- `just {name}`: {purpose}; not configured"),
        (Target::Runtime(_), _) => {
            let takes = forwarded(rig);
            format!("- `just {name}{takes}`: {purpose}")
        }
    }
}
fn purpose_of<'a>(rig: &RigCommand, command: &'a Command) -> &'a str {
    let own = Some(command.purpose.as_str()).filter(|own| !own.is_empty());
    own.unwrap_or(rig.purpose)
}
fn forwarded(rig: &RigCommand) -> &'static str {
    if rig.forwards { " ARGS" } else { "" }
}
struct Entry<'a> {
    name: &'a str,
    purpose: &'a str,
    command: &'a Command,
    invocation: String,
}
fn declared(context: &Context, entry: &Entry<'_>, tools: &[String]) {
    let Entry {
        name,
        purpose,
        command,
        invocation,
    } = entry;
    console::stdout(format!("{name}: {purpose}"));
    console::stdout(format!("  {invocation}"));
    let fixed = !command.argv.is_empty();
    match (location(command, tools), fixed) {
        (Some(path), _) => console::stdout(format!("  {}", role(context, path))),
        (None, true) => console::stdout(format!("  runs {}", command.argv.join(" "))),
        (None, false) => {}
    }
    if let Some(doc) = &command.doc {
        console::stdout(format!("  doc: {doc}"));
    }
}
// DECISION: D252
fn parameters(command: &Command) -> &'static str {
    match (command.argv.is_empty(), command.accepts_args.accepted()) {
        (true, _) => " -- PROGRAM ARGS",
        (false, true) => " -- ARGS",
        (false, false) => "",
    }
}
fn role(context: &Context, path: &str) -> String {
    let root = &context.root;
    let file = Path::new(path);
    let owner = file.parent().map(Path::display);
    let rooted = Rooted { root, path: file };
    match (rooted.describe(), owner) {
        (Some(description), Some(owner)) => format!(
            "{path}: {role}; owner {owner}: {purpose}",
            role = description.role,
            purpose = description.purpose
        ),
        _ => format!("{path}: not described by its architecture.yaml"),
    }
}
fn removed(context: &Context) {
    let removed = &context.config.tools.removed;
    let listed = !removed.is_empty();
    if listed {
        console::stdout("Removed:");
    }
    for (name, item) in removed {
        let restore = item.revision.as_ref().map_or_else(
            || "never committed; not recoverable".to_owned(),
            |revision| format!("restore: git show {revision}:{}", item.path),
        );
        console::stdout(format!("{name}: {}", item.purpose));
        console::stdout(format!(
            "  {path}: {reason}; {restore}",
            path = item.path,
            reason = item.reason
        ));
    }
}
