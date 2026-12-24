use super::recovery;
use super::session_start::session_start;
use super::tool_calls::tool_event;
use crate::agent_hooks::client_protocol::{Received, text};
use crate::settings_model::project_model::Agent;
use anyhow::{Result, bail};
use serde_json::Value;
use std::path::Path;

// DECISION: D188
// DECISION: D200
pub fn dispatch(root: &Path, raw: &str, agent: Agent) -> Result<Option<Value>> {
    let event: &Value = &serde_json::from_str(raw)?;
    let invalid_event = !event.is_object();
    if invalid_event {
        bail!("expected a hook event object");
    }
    let mut configured = match crate::project_config::settings_load::load(root) {
        Ok(configured) => configured,
        Err(error) => return Ok(recovery::respond(root, agent, event, &error)),
    };
    configured.caller.agent = Some(agent);
    match text(event, "hook_event_name") {
        "SessionStart" => session_start(root, Received { raw, event }, &configured),
        "PreToolUse" => tool_event(root, Received { raw, event }, &configured),
        _ => Ok(None),
    }
}
