// DECISION: D039
// DECISION: D189
// DECISION: D201
// DECISION: D262
use super::config::{Command, Config};

#[derive(Clone, Copy)]
pub enum Target {
    Runtime(&'static str),
    Catalog,
}

pub struct RigCommand {
    pub name: &'static str,
    pub target: Target,
    pub forwards: bool,
    pub purpose: &'static str,
}

pub struct RigGroup {
    pub name: &'static str,
    pub commands: &'static [RigCommand],
}

pub const RIG_GROUPS: [RigGroup; 7] = [
    RigGroup {
        name: "commands",
        commands: &COMMANDS,
    },
    RigGroup {
        name: "checks",
        commands: &CHECKS,
    },
    RigGroup {
        name: "delivery",
        commands: &DELIVERY,
    },
    RigGroup {
        name: "ledger",
        commands: &LEDGER,
    },
    // DECISION: D246
    RigGroup {
        name: "mode",
        commands: &MODE,
    },
    RigGroup {
        name: "lint",
        commands: &LINT,
    },
    RigGroup {
        name: "jobs",
        commands: &JOBS,
    },
];

pub fn rig_command(name: &str) -> Option<&'static RigCommand> {
    RIG_GROUPS
        .iter()
        .flat_map(|group| group.commands)
        .find(|command| command.name == name)
}

impl Config {
    pub fn project_commands(&self) -> impl Iterator<Item = (&String, &Command)> {
        self.commands
            .iter()
            .filter(|(name, _)| !configures_rig(name))
    }
    pub fn announced_commands(&self) -> impl Iterator<Item = (&String, &Command)> {
        self.commands
            .iter()
            .filter(|(_, command)| command.announce.in_context())
    }
}

fn configures_rig(name: &str) -> bool {
    rig_command(name).is_some_and(|command| match command.target {
        Target::Catalog => true,
        Target::Runtime(_) => false,
    })
}

const COMMANDS: [RigCommand; 11] = [
    RigCommand {
        name: "list",
        target: Target::Runtime("commands"),
        forwards: false,
        purpose: "List the rig and project commands with their purposes",
    },
    RigCommand {
        name: "run",
        target: Target::Runtime("run"),
        forwards: true,
        purpose: "Run a configured command by its name",
    },
    RigCommand {
        name: "read",
        target: Target::Catalog,
        forwards: true,
        purpose: "Run a program that inspects the project",
    },
    RigCommand {
        name: "write",
        target: Target::Catalog,
        forwards: true,
        purpose: "Run a program that changes the project",
    },
    RigCommand {
        name: "build",
        target: Target::Catalog,
        forwards: true,
        purpose: "Build the project",
    },
    RigCommand {
        name: "test",
        target: Target::Catalog,
        forwards: true,
        purpose: "Run the project tests",
    },
    // DECISION: D247
    RigCommand {
        name: "skill",
        target: Target::Runtime("skill"),
        forwards: true,
        purpose: "Print a skill and record it as read in this context window",
    },
    RigCommand {
        name: "decision",
        target: Target::Runtime("decision"),
        forwards: true,
        purpose: "Print a decision with its links and record it as read in this context window",
    },
    RigCommand {
        name: "invariant",
        target: Target::Runtime("invariant"),
        forwards: true,
        purpose: "Print an invariant with its links and record it as read in this context window",
    },
    // DECISION: D251
    RigCommand {
        name: "reassess",
        target: Target::Runtime("reassess"),
        forwards: true,
        purpose: "Record a reassessment that lifts a complexity checkpoint",
    },
    RigCommand {
        name: "sync",
        target: Target::Runtime("sync"),
        forwards: false,
        purpose: "Regenerate the just files from the configuration",
    },
];

const CHECKS: [RigCommand; 2] = [
    RigCommand {
        name: "check",
        target: Target::Runtime("check"),
        forwards: true,
        purpose: "Run the configured checks",
    },
    RigCommand {
        name: "config-check",
        target: Target::Runtime("config-check"),
        forwards: false,
        purpose: "Check the configuration",
    },
];

const DELIVERY: [RigCommand; 5] = [
    RigCommand {
        name: "resume",
        target: Target::Runtime("resume"),
        forwards: false,
        purpose: "Show State, Plan, Git and check evidence for resuming work",
    },
    RigCommand {
        name: "report",
        target: Target::Runtime("report"),
        forwards: false,
        purpose: "Summarize command timing, check evidence and repeated failures",
    },
    RigCommand {
        name: "feature-start",
        target: Target::Runtime("feature-start"),
        forwards: true,
        purpose: "Create a feature branch",
    },
    RigCommand {
        name: "feature-merge",
        target: Target::Runtime("feature-merge"),
        forwards: false,
        purpose: "Gate the feature branch and merge it into the base",
    },
    // DECISION: D213
    RigCommand {
        name: "approve",
        target: Target::Runtime("approve"),
        forwards: false,
        purpose: "Approve proposed changes; only the user runs it",
    },
];

const LEDGER: [RigCommand; 1] = [RigCommand {
    name: "ledger",
    target: Target::Runtime("ledger"),
    forwards: true,
    purpose: "List, show, create, move and delete cards and give the next decision number",
}];

const MODE: [RigCommand; 2] = [
    RigCommand {
        name: "master",
        target: Target::Runtime("master"),
        forwards: false,
        purpose: "Switch to mode master; only the user runs it",
    },
    RigCommand {
        name: "slave",
        target: Target::Runtime("slave"),
        forwards: false,
        purpose: "Switch to mode slave; only the user runs it",
    },
];

const LINT: [RigCommand; 8] = [
    RigCommand {
        name: "lint",
        target: Target::Runtime("lint"),
        forwards: true,
        purpose: "Lint the project",
    },
    RigCommand {
        name: "lint-rules",
        target: Target::Runtime("lint-rules"),
        forwards: false,
        purpose: "List the lint rules",
    },
    RigCommand {
        name: "lint-config-check",
        target: Target::Runtime("lint-config-check"),
        forwards: true,
        purpose: "Check the lint settings",
    },
    RigCommand {
        name: "lint-rule",
        target: Target::Runtime("lint-rule"),
        forwards: true,
        purpose: "Describe one lint rule",
    },
    RigCommand {
        name: "lint-explain",
        target: Target::Runtime("lint-explain"),
        forwards: true,
        purpose: "Explain the lint selection of a path",
    },
    RigCommand {
        name: "lint-edges",
        target: Target::Runtime("lint-edges"),
        forwards: true,
        purpose: "Show the measured edges of a directory",
    },
    RigCommand {
        name: "lint-tree",
        target: Target::Runtime("lint-tree"),
        forwards: true,
        purpose: "Print a directory as a tree of names",
    },
    RigCommand {
        name: "lint-structure",
        target: Target::Runtime("lint-structure"),
        forwards: true,
        purpose: "Score how names show what each directory does",
    },
];

const JOBS: [RigCommand; 6] = [
    RigCommand {
        name: "jobs",
        target: Target::Runtime("jobs"),
        forwards: false,
        purpose: "List the managed runs",
    },
    RigCommand {
        name: "job-status",
        target: Target::Runtime("job-status"),
        forwards: true,
        purpose: "Inspect a managed run",
    },
    RigCommand {
        name: "job-logs",
        target: Target::Runtime("job-logs"),
        forwards: true,
        purpose: "Read the output of a managed run",
    },
    RigCommand {
        name: "job-start",
        target: Target::Runtime("job-start"),
        forwards: true,
        purpose: "Start a command in the background",
    },
    RigCommand {
        name: "job-stop",
        target: Target::Runtime("job-stop"),
        forwards: true,
        purpose: "Stop an owned run",
    },
    RigCommand {
        name: "job-cleanup",
        target: Target::Runtime("job-cleanup"),
        forwards: true,
        purpose: "Remove finished runs",
    },
];
