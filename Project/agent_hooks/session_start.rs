use super::client_protocol::Received;
use super::client_protocol::mode_failure;
use super::client_protocol::state_failure;
use super::demands::state_directory;
use super::project_hooks;
use super::reminder;
use crate::agent_hooks::client_protocol::context;
use crate::agent_hooks::client_protocol::text;
use crate::command_runner::tool_registry;
use crate::settings_model::diagnostics::named_skills::{Force, SkillCall, explanation};
use crate::settings_model::project_model::Context;
use crate::settings_model::project_model::HookEvent;
use crate::settings_model::project_model::Mode;
use crate::system_access::console;
use crate::system_access::vcs::Repository;
use crate::{change_delivery, project_memory};
use anyhow::Result;
use serde_json::Value;
use std::path::{Path, PathBuf};

// DECISION: D230
const RENEWING_SOURCES: [&str; 3] = ["startup", "clear", "compact"];

// DECISION: D277
const SUMMARIZED: &str = "This conversation was compacted. Its summary is not a source of rules: take rules from CLAUDE.md or AGENTS.md, the skills and the user's messages quoted verbatim. A rule the summary states without such a quote does not apply.";

// DECISION: D230
fn lift_compaction(event: &Value, configured: &Context) -> Option<String> {
    let renewed = RENEWING_SOURCES.contains(&text(event, "source"));
    let error = renewed
        .then(|| change_delivery::lift_compaction(configured).err())
        .flatten()?;
    console::stderr(format!("compaction requirement: {error:#}"));
    Some(format!(
        "AgentRig could not lift the compaction requirement of the last merge: {error:#}. Every tool call stays refused; ask the user to repair the runtime directory {}.",
        configured.config.paths.runtime
    ))
}

pub(super) fn session_start(
    root: &Path,
    received: Received<'_>,
    configured: &Context,
) -> Result<Option<Value>> {
    let event = received.event;
    let mut message = resumption(root, configured);
    let summarized = text(event, "source") == "compact";
    if summarized {
        message.push_str(&format!("\n\n{SUMMARIZED}"));
    }
    let failures = [lift_compaction(event, configured), unhooked(configured)];
    for failure in failures.into_iter().flatten() {
        message.push_str(&format!("\n\n{failure}"));
    }
    let mode = told_mode(configured, &mut message);
    if let Some(failure) = tracked(event, configured, mode) {
        message.push_str(&format!("\n\n{failure}"));
    }
    // DECISION: D280
    for said in project_hooks::at_start(configured, received.raw) {
        message.push_str(&format!("\n\n{said}"));
    }
    Ok(Some(context(HookEvent::SessionStart, &message)))
}

fn unhooked(configured: &Context) -> Option<String> {
    let directory = configured.config.paths.service_path("hooks");
    let registered = Repository::discover(&configured.root).and_then(|found| {
        found.map_or(Ok(true), |repository| {
            repository.hooks_registered(&directory)
        })
    });
    let reason = match registered {
        Ok(true) => return None,
        Ok(false) => format!("core.hooksPath does not name {directory}"),
        Err(error) => format!("their registration could not be read: {error:#}"),
    };
    Some(format!(
        "The Git hooks of AgentRig do not run in this clone, so a commit skips the gate: {reason}. Run `just sync` before you commit."
    ))
}

fn resumption(root: &Path, configured: &Context) -> String {
    let memory = root.join(&configured.config.paths.memory);
    let full = introduced(configured);
    let briefing = project_memory::briefing(&memory);
    let commands = tool_registry::announced(configured);
    format!(
        "{briefing}\n\nResume from {state} and {work}. Compare the recorded task, VAC, checks, blockers, and next action with current Git status, diff, and recent commits before acting. State may be stale after an interruption; current contracts and Git take precedence. Missing State is a recovery task, not evidence that previous work completed.\n\n{commands}\n\n{full}",
        state = memory.join("State.md").display(),
        work = resumed(configured, &memory).display(),
    )
}

// DECISION: D246
fn told_mode(configured: &Context, message: &mut String) -> Option<Mode> {
    match crate::project_config::runtime_records::mode(configured) {
        Ok(mode) => {
            message.push_str(&format!("\n\nAgentRig is in {}.", mode.described()));
            Some(mode)
        }
        Err(error) => {
            message.push_str(&format!("\n\n{}", mode_failure(&error)));
            None
        }
    }
}

fn tracked(event: &Value, configured: &Context, mode: Option<Mode>) -> Option<String> {
    let started = state_directory(configured)
        .and_then(|directory| reminder::start_at(event, &directory, mode));
    let error = started.err()?;
    console::stderr(format!("session reminder state: {error}"));
    Some(state_failure(configured, &error))
}

// DECISION: D282
fn resumed(configured: &Context, memory: &Path) -> PathBuf {
    let plan = memory.join(project_memory::PLAN);
    match project_memory::active_card(configured) {
        Ok(card) => card.unwrap_or(plan),
        Err(error) => {
            console::stderr(format!("active card: {error:#}"));
            plan
        }
    }
}

// DECISION: D293
fn introduced(configured: &Context) -> String {
    let discipline = configured.config.hooks.discipline_skill.as_ref();
    discipline
        .map(|skill| {
            let calls = [SkillCall::of(&configured.caller.skill(skill))];
            let why = explanation(&calls, Force::Hint, "apply it before any further reasoning");
            format!("{marker}\n\n{why}", marker = reminder::FULL)
        })
        .unwrap_or_default()
}
