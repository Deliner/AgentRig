use crate::settings_model::project_model::{Context, HookEvent};
use serde_json::{Value, json};

pub fn context(event: HookEvent, message: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": event.name(), "additionalContext": message}})
}
pub fn deny(reason: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "PreToolUse",
        "permissionDecision": "deny", "permissionDecisionReason": reason}})
}

pub fn marks_failure(error: &anyhow::Error) -> String {
    format!(
        "AgentRig refused this call: it could not tell which decisions mark what it changes: {error:#}."
    )
}

pub fn mode_failure(error: &anyhow::Error) -> String {
    format!(
        "AgentRig could not read the mode the user switched: {error:#}. It refuses calls that change protected files; ask the user to switch the mode again with `just master` or `just slave`."
    )
}

pub fn state_failure(configured: &Context, error: &anyhow::Error) -> String {
    format!(
        "Hook session state unavailable: {error}. Ask the user to repair the state storage under {} or the hook transcript_path. Until then a call that needs a required skill or record stops every time, because no reading can be recorded; calls without one proceed.",
        configured
            .root
            .join(&configured.config.paths.runtime)
            .display()
    )
}
