// DECISION: D020
// DECISION: D015
// DECISION: D013
// DECISION: D047
pub mod input;
mod marked_code;
mod project_hooks;
mod reassessment;
mod recovery;
mod reminder;
mod responses;
mod rewritten;
mod shell_guard;
mod skill_requirements;
#[cfg(test)]
mod tests;
mod tools;
mod transcript;

use self::input::{paths, target, text};
use self::marked_code::Mark;
use self::responses::context;
use self::shell_guard::Report;
use self::skill_requirements::Answer;
use self::tools::Tool;
use crate::command_runner::tool_registry;
use crate::shared::console;
use crate::shared::diagnostics::named_skills::{Force, SkillCall, explanation, proposal};
use crate::shared::project_model::Agent;
use crate::shared::project_model::Context;
use crate::shared::project_model::HookEvent;
use crate::shared::project_model::Mode;
use crate::shared::project_model::RouteEvent;
use crate::shared::vcs::Repository;
use crate::{change_delivery, project_memory};
use anyhow::{Result, bail};
pub use reassessment::stated_reassessment;
pub use responses::deny;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// DECISION: D230
const RENEWING_SOURCES: [&str; 3] = ["startup", "clear", "compact"];
// DECISION: D277
const SUMMARIZED: &str = "This conversation was compacted. Its summary is not a source of rules: take rules from CLAUDE.md or AGENTS.md, the skills and the user's messages quoted verbatim. A rule the summary states without such a quote does not apply.";

#[derive(Clone, Copy)]
enum Reminding {
    Active,
    Suppressed,
}
impl Reminding {
    fn active(self) -> bool {
        match self {
            Self::Active => true,
            Self::Suppressed => false,
        }
    }
}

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
#[derive(Clone, Copy)]
struct Received<'a> {
    raw: &'a str,
    event: &'a Value,
}
fn tool_event(root: &Path, received: Received<'_>, configured: &Context) -> Result<Option<Value>> {
    let event = received.event;
    let tool = tools::classify(event);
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
        Tool::Refused => Ok(Some(deny(&tools::refusal(event)))),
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
// DECISION: D280
fn vetoed(configured: &Context, received: Received<'_>) -> Option<Value> {
    let refused = project_hooks::refusal(configured, received.raw);
    let tool = text(received.event, "tool_name");
    refused.map(|refusal| {
        deny(&format!(
            "AgentRig stopped this {tool} call before it ran: {refusal}"
        ))
    })
}
fn session_start(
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
fn protected(configured: &Context, paths: &[PathBuf]) -> Option<Value> {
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
struct Demand {
    found: Vec<skill_requirements::Occurrence>,
    marked: BTreeSet<Mark>,
    report: Option<Report>,
    reminding: Reminding,
}
// DECISION: D047
// DECISION: D247
fn respond(received: Received<'_>, configured: &Context, demand: Demand) -> Result<Option<Value>> {
    let event = received.event;
    let (mut answer, session) = consulted(event, configured, demand)?;
    // DECISION: D280
    let cleared = !answer.blocks();
    if let Some(refusal) = cleared.then(|| vetoed(configured, received)).flatten() {
        return Ok(Some(refusal));
    }
    let unsaved = session.and_then(|session| session.save().err());
    if let Some(error) = unsaved {
        console::stderr(format!("complexity reminder: {error}"));
        answer.discipline = None;
        answer.notes.push(state_failure(configured, &error));
    }
    Ok(answer.output(configured, text(event, "tool_name")))
}
fn consulted(
    event: &Value,
    configured: &Context,
    demand: Demand,
) -> Result<(Answer, Option<reminder::Session>)> {
    let Demand {
        found,
        marked,
        report,
        reminding,
    } = demand;
    let reader = skill_requirements::Reader::of(event);
    Ok(match reminder::open(event, &state_directory(configured)?) {
        Ok(mut session) => {
            let mut answer = remind(event, configured, session.state_mut(), reminding);
            answer
                .notes
                .extend(switched(configured, session.state_mut()));
            if let Some(report) = report {
                let unmoved = reported(event, configured, session.state_mut(), &report);
                answer.notes.extend(unmoved);
            }
            answer.found =
                skill_requirements::pending(session.state_mut(), reader, configured, found)?;
            answer.unread = skill_requirements::unread(session.state_mut(), reader, marked);
            (answer, Some(session))
        }
        Err(error) => {
            console::stderr(format!("complexity reminder: {error}"));
            let answer = Answer {
                discipline: None,
                found,
                unread: marked,
                notes: vec![state_failure(configured, &error)],
            };
            (answer, None)
        }
    })
}
// DECISION: D251
fn reported(
    event: &Value,
    configured: &Context,
    state: &mut Value,
    report: &Report,
) -> Option<String> {
    let moved = match report {
        Report::Reading(skill) => {
            let reader = skill_requirements::Reader::of(event);
            skill_requirements::record(state, reader, skill);
            reassessment::refreshed(event, configured, state, skill)
        }
        Report::Record(id) => {
            let reader = skill_requirements::Reader::of(event);
            skill_requirements::record(state, reader, Path::new(id));
            Ok(())
        }
        Report::Reassessment => reassessment::reassessed(event, state),
    };
    moved.err().map(|error| state_failure(configured, &error))
}
fn remind(event: &Value, configured: &Context, state: &mut Value, reminding: Reminding) -> Answer {
    let active = reminding.active();
    let due = if active {
        reassessment::checkpoint(event, configured, state)
    } else {
        Ok(None)
    };
    let mut answer = Answer {
        discipline: None,
        found: Vec::new(),
        unread: BTreeSet::new(),
        notes: Vec::new(),
    };
    match due {
        Ok(due) => answer.discipline = due,
        Err(error) => {
            console::stderr(format!("complexity reminder: {error}"));
            answer.notes.push(state_failure(configured, &error));
        }
    }
    answer
}
// DECISION: D246
fn switched(configured: &Context, state: &mut Value) -> Option<String> {
    let mode = match crate::project_config::runtime_records::mode(configured) {
        Ok(mode) => mode,
        Err(error) => return Some(mode_failure(&error)),
    };
    let current = serde_json::json!(mode);
    let reported = state["mode"].clone();
    state["mode"] = current.clone();
    let unchanged = reported.is_null() || reported == current;
    if unchanged {
        return None;
    }
    Some(format!("AgentRig is now in {}.", mode.described()))
}
fn marks_failure(error: &anyhow::Error) -> String {
    format!(
        "AgentRig refused this call: it could not tell which decisions mark what it changes: {error:#}."
    )
}
fn mode_failure(error: &anyhow::Error) -> String {
    format!(
        "AgentRig could not read the mode the user switched: {error:#}. It refuses calls that change protected files; ask the user to switch the mode again with `just master` or `just slave`."
    )
}
// DECISION: D253
fn state_directory(configured: &Context) -> Result<PathBuf> {
    Ok(crate::project_config::runtime_records::records(configured)?.join("reminders"))
}
fn state_failure(configured: &Context, error: &anyhow::Error) -> String {
    format!(
        "Hook session state unavailable: {error}. Ask the user to repair the state storage under {} or the hook transcript_path. Until then a call that needs a required skill or record stops every time, because no reading can be recorded; calls without one proceed.",
        configured
            .root
            .join(&configured.config.paths.runtime)
            .display()
    )
}

// DECISION: D248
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
