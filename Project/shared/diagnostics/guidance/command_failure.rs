use super::configured_guidance::{Guidance, UNNAMED_SKILL, configured, repair};
use crate::shared::calling_agent::Agent;
use crate::shared::diagnostics::rerun_command::{Invocation, invocation};

// DECISION: D188
pub fn failure(error: &anyhow::Error) -> String {
    let Invocation {
        root,
        command,
        rerun,
    } = invocation();
    let skill = configured(&root)
        .and_then(|config| repair(&root, &config, &command, Agent::calling()))
        .unwrap_or_else(|| UNNAMED_SKILL.to_owned());
    Guidance {
        level: "ERROR",
        id: &command,
        location: &root.display().to_string(),
        message: &format!("{error:#}"),
        skill: &skill,
        rerun: &rerun,
    }
    .to_string()
}
