use crate::shared::project_model::{Command, Config, RIG_GROUPS, RigCommand, Target, rig_command};
use anyhow::{Result, ensure};

// DECISION: D262
const PROJECT_GROUP: &str = "project";

pub struct Justfile {
    pub path: String,
    pub source: String,
}
// DECISION: D039
// DECISION: D189
// DECISION: D201
// DECISION: D262
pub fn justfiles(config: &Config) -> Result<Vec<Justfile>> {
    let path = config.paths.service_path("bin/agentrig");
    let binary = shell_words::quote(&path);
    let mut groups: Vec<(&str, Vec<String>)> = RIG_GROUPS
        .iter()
        .map(|group| {
            let recipes = group
                .commands
                .iter()
                .map(|command| supplied(command).source(&binary));
            (group.name, recipes.collect())
        })
        .collect();
    groups.push((PROJECT_GROUP, project(&binary, config)?));
    Ok(files(groups))
}
// DECISION: D212
fn files(groups: Vec<(&str, Vec<String>)>) -> Vec<Justfile> {
    let mut root = "set positional-arguments := true\n\n".to_owned();
    let mut files: Vec<Justfile> = groups
        .into_iter()
        .map(|(group, recipes)| {
            let path = format!(".agentrig/just/{group}.just");
            root.push_str(&format!("import '{path}'\n"));
            Justfile {
                path,
                source: recipes.join("\n"),
            }
        })
        .collect();
    files.push(Justfile {
        path: "justfile".into(),
        source: root,
    });
    files
}
enum Body {
    Invoked(String),
    // DECISION: D263
    Installer(String),
}
struct Recipe<'a> {
    name: &'a str,
    body: Body,
    forwards: bool,
}
impl Recipe<'_> {
    fn source(self, binary: &str) -> String {
        let Self {
            name,
            body,
            forwards,
        } = self;
        let (parameters, forwarded) = if forwards {
            (" *args", " \"$@\"")
        } else {
            ("", "")
        };
        let (comment, line) = match body {
            Body::Invoked(invoked) => (
                format!("invoke {invoked}; Why: use the configured native runtime"),
                format!("{binary} {invoked} --root ."),
            ),
            Body::Installer(line) => (
                "install the runtime; Why: work before an installed runtime exists".to_owned(),
                line,
            ),
        };
        format!("# What: {comment}.\n{name}{parameters}:\n    @{line}{forwarded}\n")
    }
}
fn supplied(command: &RigCommand) -> Recipe<'_> {
    let invoked = match command.target {
        Target::Runtime(invoked) => invoked.to_owned(),
        Target::Catalog => format!("run {}", command.name),
    };
    Recipe {
        name: command.name,
        body: Body::Invoked(invoked),
        forwards: command.forwards,
    }
}
// DECISION: D262
fn project(binary: &str, config: &Config) -> Result<Vec<String>> {
    config
        .project_commands()
        .map(|(name, command)| Ok(declared(config, name, command)?.source(binary)))
        .collect()
}
fn declared<'a>(config: &Config, name: &'a str, command: &Command) -> Result<Recipe<'a>> {
    ensure!(
        rig_command(name).is_none(),
        "command {name} has the name of a rig command; rename it in .agentrig/commands.yaml"
    );
    ensure!(
        recipe_name(name),
        "command {name} cannot be a just recipe; name it with Latin letters, digits, - and _, starting with a letter"
    );
    let installs = config.git.install.as_deref() == Some(name);
    let body = if installs {
        Body::Installer(installer(command)?)
    } else {
        Body::Invoked(format!("run {name}"))
    };
    Ok(Recipe {
        name,
        body,
        forwards: command.accepts_args.accepted(),
    })
}
// DECISION: D263
fn installer(command: &Command) -> Result<String> {
    let fixed = command.cwd == "." && !command.argv.is_empty();
    ensure!(
        fixed,
        "the command that git.install names needs an argv and runs at the project root; correct it in .agentrig/commands.yaml"
    );
    Ok(shell_words::join(&command.argv))
}
fn recipe_name(name: &str) -> bool {
    let mut characters = name.chars();
    let starts = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic());
    starts && characters.all(|next| next.is_ascii_alphanumeric() || "-_".contains(next))
}
