use super::configured_guidance::{Guidance, UNNAMED_SKILL, configured, repair};
use crate::settings_model::diagnostics::rerun_command::{Invocation, invocation};
use crate::settings_model::project_model::Agent;

// DECISION: D188
pub fn failure(error: &anyhow::Error) -> String {
    let Invocation {
        root,
        command,
        rerun,
    } = invocation();
    let skill = configured(&root)
        .and_then(|config| repair(&root, &config, Agent::calling()))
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
