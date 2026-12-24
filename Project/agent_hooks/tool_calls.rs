use super::client_protocol;
use super::client_protocol::Received;
use super::client_protocol::deny;
use super::client_protocol::marks_failure;
use super::client_protocol::mode_failure;
use super::demands::Demand;
use super::demands::Reminding;
use super::demands::respond;
use super::demands::vetoed;
use super::marked_code;
use super::shell_guard;
use super::skill_requirements;
use crate::agent_hooks::client_protocol::Tool;
use crate::agent_hooks::client_protocol::{paths, target};
use crate::change_delivery;
use crate::settings_model::diagnostics::named_skills::proposal;
use crate::settings_model::project_model::Context;
use crate::settings_model::project_model::RouteEvent;
use anyhow::Result;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(super) fn tool_event(
    root: &Path,
    received: Received<'_>,
    configured: &Context,
) -> Result<Option<Value>> {
    let event = received.event;
    let tool = client_protocol::classify(event);
    let awaited = tool
        .waits_for_compaction()
        .then(|| compaction_refusal(configured))
        .flatten();
    if let Some(refusal) = awaited {
        return Ok(Some(refusal));
    }
    match tool {
        Tool::Shell => shell_event(received, configured),
        Tool::Edit => edit_event(root, received, configured),
        Tool::Passive | Tool::Compact => Ok(vetoed(configured, received)),
        Tool::Refused => Ok(Some(deny(&client_protocol::refusal(event)))),
    }
}

// DECISION: D230
fn compaction_refusal(configured: &Context) -> Option<Value> {
    match change_delivery::compaction_due(configured) {
        Ok(due) => due.map(deny),
        Err(error) => Some(deny(&format!(
            "AgentRig refused this call: it could not read whether a merge requires compacting this conversation: {error:#}. Ask the user to repair the runtime directory {}.",
            configured.config.paths.runtime
        ))),
    }
}

fn shell_event(received: Received<'_>, configured: &Context) -> Result<Option<Value>> {
    let event = received.event;
    // DECISION: D201
    let inspected = shell_guard::arguments(shell_guard::command(event))
        .and_then(|argv| shell_guard::inspect(configured, &argv));
    let shell = match inspected {
        Ok(shell) => shell,
        Err(error) => return Ok(Some(deny(&error.to_string()))),
    };
    if let Some(refusal) = protected(configured, &shell.named) {
        return Ok(Some(refusal));
    }
    if let Some(refusal) = untracked(configured, &shell.written) {
        return Ok(Some(refusal));
    }
    // DECISION: D196
    // DECISION: D254
    let mut found = skill_requirements::writes(configured, &shell.written);
    found.extend(skill_requirements::queued(configured, &shell.queued));
    if shell.check {
        found.extend(skill_requirements::events(
            configured,
            RouteEvent::Check,
            "VAC check entry",
        ));
    }
    // DECISION: D281
    let touched = [shell.written, shell.named].concat();
    let marked = match marked_code::written(configured, &touched) {
        Ok(marked) => marked,
        Err(error) => return Ok(Some(deny(&marks_failure(&error)))),
    };
    let demand = Demand {
        found,
        marked,
        report: shell.report,
        reminding: Reminding::Suppressed,
    };
    respond(received, configured, demand)
}

fn edit_event(root: &Path, received: Received<'_>, configured: &Context) -> Result<Option<Value>> {
    let event = received.event;
    let paths: Vec<_> = paths(event)
        .iter()
        .filter_map(|path| target(root, event, path))
        .collect();
    if let Some(refusal) = protected(configured, &paths) {
        return Ok(Some(refusal));
    }
    if let Some(refusal) = untracked(configured, &paths) {
        return Ok(Some(refusal));
    }
    // DECISION: D281
    let marked = match marked_code::edited(configured, event) {
        Ok(marked) => marked,
        Err(error) => return Ok(Some(deny(&marks_failure(&error)))),
    };
    let demand = Demand {
        found: skill_requirements::edits(configured, &paths)?,
        marked,
        report: None,
        reminding: Reminding::Active,
    };
    respond(received, configured, demand)
}

// DECISION: D213
pub(super) fn protected(configured: &Context, paths: &[PathBuf]) -> Option<Value> {
    let unnamed = paths.is_empty();
    if unnamed {
        return None;
    }
    // DECISION: D246
    let mode = match crate::project_config::runtime_records::mode(configured) {
        Ok(mode) => mode,
        Err(error) => return Some(deny(&mode_failure(&error))),
    };
    let mut touched: Vec<String> = paths
        .iter()
        .filter(|path| configured.protection.closed_to_agents(path, mode))
        .map(|path| shown(path))
        .collect();
    touched.dedup();
    let allowed = touched.is_empty();
    if allowed {
        return None;
    }
    let files = touched.join(", ");
    let proposed = proposal(&configured.protection_skill());
    Some(deny(&format!(
        "AgentRig refused this call: it changes the protected enforcement files {files}. Agents do not change them directly.\n\n{proposed}"
    )))
}

fn untracked(configured: &Context, written: &[PathBuf]) -> Option<Value> {
    let error = change_delivery::track_proposals(configured, written).err()?;
    Some(deny(&format!(
        "AgentRig refused this call: it could not record the content that a proposed file is made from: {error:#}."
    )))
}

fn shown(path: &Path) -> String {
    let root = path.as_os_str().is_empty();
    if root {
        ".".into()
    } else {
        path.display().to_string()
    }
}
