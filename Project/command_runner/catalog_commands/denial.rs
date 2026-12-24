// DECISION: D288
// DECISION: D254
use super::writes::{allowed, declared_writes};
use crate::command_runner::jobs::Interruption;
use crate::project_config::shell_areas::{Area, shell_areas};
use crate::settings_model::project_model::{Access, Command, Route};
use crate::settings_model::project_model::{Context, Kind};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result, bail};
use std::path::{Path, PathBuf};

// DECISION: D254
#[derive(Clone, Copy)]
pub(super) enum Requester {
    Agent,
    Rig,
}
impl Requester {
    pub fn interruption(self) -> Interruption {
        match self {
            Self::Agent => Interruption::KeepsCode,
            Self::Rig => Interruption::SetsCode,
        }
    }
}

pub(super) struct Run<'a> {
    pub name: &'a str,
    pub argv: &'a [String],
    pub access: Access,
}

struct Specified<'a> {
    run: &'a Run<'a>,
    command: &'a Command,
}

pub(super) struct Denial {
    paths: Vec<PathBuf>,
    routed: Vec<Routed>,
    listing: Listing,
}
struct Listing {
    paths: Vec<PathBuf>,
    explanation: Option<String>,
}
impl Denial {
    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }
    pub fn listed(&self) -> &[PathBuf] {
        &self.listing.paths
    }
    // DECISION: D254
    pub fn explanation(&self) -> Option<String> {
        if let Some(allowed) = &self.listing.explanation {
            return Some(allowed.clone());
        }
        let unrouted = self.routed.is_empty();
        if unrouted {
            return None;
        }
        let mut listed: Vec<String> = self.routed.iter().map(Routed::describe).collect();
        listed.sort_unstable();
        listed.dedup();
        let areas = listed.join("; ");
        Some(format!(
            "AgentRig refused this run every write under: {areas}. A file there is changed by an edit, or by a command whose commands.yaml entry declares it in writes. What the command already did is not undone."
        ))
    }
}

struct Routed {
    prefix: PathBuf,
    skill: String,
}
impl Routed {
    fn describe(&self) -> String {
        let Self { prefix, skill } = self;
        let prefix = prefix.display();
        format!("{prefix} (skill {skill})")
    }
}

struct Missing<'a> {
    name: &'a str,
    path: &'a Path,
    kind: Kind,
    refusal: String,
}

pub(super) fn of(context: &Context, run: &Run<'_>, requester: Requester) -> Result<Denial> {
    let command = context
        .config
        .commands
        .get(run.name)
        .with_context(|| format!("unknown command {}", run.name))?;
    let specified = Specified { run, command };
    let unlisted = command.writes.is_empty();
    let routed = match requester {
        Requester::Agent if unlisted => routed(context, &specified)?,
        Requester::Agent | Requester::Rig => Vec::new(),
    };
    let listing = listing(context, &specified)?;
    let closed = closed(context, &specified)?;
    let under_routes = routed
        .iter()
        .map(|routed| context.root.join(&routed.prefix));
    let paths: Vec<PathBuf> = closed.into_iter().chain(under_routes).collect();
    Ok(Denial {
        paths,
        routed,
        listing,
    })
}
fn listing(context: &Context, specified: &Specified<'_>) -> Result<Listing> {
    let Specified { run, command } = specified;
    let paths = allowed(context, run.name, command)?;
    let listed = !paths.is_empty();
    let explanation = listed.then(|| {
        let name = run.name;
        let entries = command.writes.join(", ");
        format!(
            "AgentRig let this run write only its temporary directory and: {entries} (writes of command {name} in commands.yaml). What the command already did is not undone."
        )
    });
    Ok(Listing { paths, explanation })
}
// DECISION: D254
fn routed(context: &Context, specified: &Specified<'_>) -> Result<Vec<Routed>> {
    let Specified { run, command } = specified;
    let chosen_by_the_caller = command.argv.is_empty();
    let git = run.argv.first().is_some_and(|program| program == "git");
    let direct_git = chosen_by_the_caller && git;
    let exempt = run.access.read_only() || command.own_sandboxes || direct_git;
    if exempt {
        return Ok(Vec::new());
    }
    let declared = declared_writes(context, command, run.argv);
    let mut routed = Vec::new();
    for route in &context.config.hooks.routes {
        let undeclared =
            shell_areas(route).filter(|area| !declared.iter().any(|path| area.overlaps(path)));
        for area in undeclared {
            routed.push(refused(context, specified, Covered { route, area })?);
        }
    }
    Ok(routed)
}
struct Covered<'a> {
    route: &'a Route,
    area: Area,
}
// DECISION: D254
fn refused(context: &Context, specified: &Specified<'_>, covered: Covered<'_>) -> Result<Routed> {
    let Area { prefix, kind } = covered.area;
    let skill = context.caller.skill(&covered.route.skill);
    let path = prefix.display();
    let refusal = format!(
        "{path} lies under skill {skill}, is missing and not declared, so the sandbox cannot refuse creating it; create it by an edit"
    );
    present(
        context,
        Missing {
            name: specified.run.name,
            path: &prefix,
            kind,
            refusal,
        },
    )?;
    Ok(Routed { prefix, skill })
}
// DECISION: D288
fn closed(context: &Context, specified: &Specified<'_>) -> Result<Vec<PathBuf>> {
    let Specified { run, command } = specified;
    let chosen_by_the_caller = command.argv.is_empty();
    match run.access {
        Access::Project if chosen_by_the_caller => {}
        Access::Project | Access::ReadOnly | Access::Unconfined => return Ok(Vec::new()),
    }
    let mode = crate::project_config::runtime_records::mode(context)?;
    context
        .protection
        .closed(mode)
        .map(|closed| {
            let path = closed.path.display();
            let refusal = format!(
                "{path} is closed to the agent and missing, so the sandbox cannot refuse writing it; ask the user to restore it"
            );
            present(
                context,
                Missing {
                    name: run.name,
                    path: closed.path,
                    kind: closed.kind,
                    refusal,
                },
            )
        })
        .collect()
}
// DECISION: D288
fn present(context: &Context, missing: Missing<'_>) -> Result<PathBuf> {
    let path = context.root.join(missing.path);
    let exists = fs::try_exists(&path)?;
    if exists {
        return Ok(path);
    }
    match missing.kind {
        Kind::Directory => {
            fs::create_dir_all(&path).with_context(|| format!("{} is not run", missing.name))?
        }
        Kind::OptionalFile => {}
        Kind::File => bail!("{} is not run: {}", missing.name, missing.refusal),
    }
    Ok(path)
}
