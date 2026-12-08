use crate::command_runner::jobs::Command as JobCommand;
use anyhow::{Result, bail};

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Command {
    Init,
    GuardCommit,
    GuardReference,
    Check,
    Skill,
    Reassess,
    Sync,
    Runner(Runner),
    Configured(Configured),
}
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Runner {
    JobStart,
    JobRun,
    Jobs(JobCommand),
}
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Configured {
    RuntimeAdd,
    Doctor,
    ConfigCheck,
    Commands,
    Run,
    Report,
    Resume,
    Decision,
    Invariant,
    Ledger,
    FeatureStart,
    FeatureMerge,
    FeaturePush,
    StateReset,
    Approve,
    ProposePin,
    Master,
    Slave,
}
const NAMES: &[(&str, Command)] = &[
    ("init", Command::Init),
    ("runtime-add", Command::Configured(Configured::RuntimeAdd)),
    // DECISION: D262
    ("sync", Command::Sync),
    ("guard-commit", Command::GuardCommit),
    ("guard-reference", Command::GuardReference),
    ("check", Command::Check),
    ("doctor", Command::Configured(Configured::Doctor)),
    ("config-check", Command::Configured(Configured::ConfigCheck)),
    ("commands", Command::Configured(Configured::Commands)),
    ("run", Command::Configured(Configured::Run)),
    ("report", Command::Configured(Configured::Report)),
    ("resume", Command::Configured(Configured::Resume)),
    // DECISION: D247
    ("skill", Command::Skill),
    ("decision", Command::Configured(Configured::Decision)),
    ("invariant", Command::Configured(Configured::Invariant)),
    // DECISION: D251
    ("reassess", Command::Reassess),
    ("ledger", Command::Configured(Configured::Ledger)),
    (
        "feature-start",
        Command::Configured(Configured::FeatureStart),
    ),
    (
        "feature-merge",
        Command::Configured(Configured::FeatureMerge),
    ),
    ("feature-push", Command::Configured(Configured::FeaturePush)),
    ("state-reset", Command::Configured(Configured::StateReset)),
    // DECISION: D213
    ("approve", Command::Configured(Configured::Approve)),
    // DECISION: D218
    ("propose-pin", Command::Configured(Configured::ProposePin)),
    // DECISION: D246
    ("master", Command::Configured(Configured::Master)),
    ("slave", Command::Configured(Configured::Slave)),
    ("job-start", Command::Runner(Runner::JobStart)),
    ("_job-run", Command::Runner(Runner::JobRun)),
    ("jobs", Command::Runner(Runner::Jobs(JobCommand::List))),
    (
        "job-status",
        Command::Runner(Runner::Jobs(JobCommand::Status)),
    ),
    ("job-logs", Command::Runner(Runner::Jobs(JobCommand::Logs))),
    ("job-stop", Command::Runner(Runner::Jobs(JobCommand::Stop))),
    (
        "job-cleanup",
        Command::Runner(Runner::Jobs(JobCommand::Cleanup)),
    ),
];
impl Command {
    pub fn parse(name: &str) -> Option<Self> {
        NAMES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, command)| *command)
    }
    fn name(self) -> &'static str {
        NAMES
            .iter()
            .find(|(_, command)| *command == self)
            .map_or("", |(name, _)| name)
    }
}

pub(super) fn validate_arguments(command: Configured, args: &[String]) -> Result<()> {
    let usage = match command {
        Configured::Doctor
        | Configured::RuntimeAdd
        | Configured::Resume
        | Configured::Report
        | Configured::ConfigCheck
        | Configured::Commands
        | Configured::FeatureMerge
        | Configured::FeaturePush
        | Configured::StateReset
        | Configured::Approve
        | Configured::Master
        | Configured::Slave => (!args.is_empty()).then(|| {
            format!(
                "{name} takes no arguments",
                name = Command::Configured(command).name()
            )
        }),
        Configured::FeatureStart => (args.len() != 1).then(|| "feature-start NAME".to_owned()),
        Configured::ProposePin => (args.len() != 1).then(|| "propose-pin REVISION".to_owned()),
        Configured::Decision => (args.len() != 1).then(|| "decision DNNN".to_owned()),
        Configured::Invariant => (args.len() != 1).then(|| "invariant INNN".to_owned()),
        Configured::Run | Configured::Ledger => None,
    };
    if let Some(usage) = usage {
        bail!(usage);
    }
    Ok(())
}
