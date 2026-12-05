// DECISION: D020
// DECISION: D015
// DECISION: D014
// DECISION: D013
// DECISION: D011
// DECISION: D003
// DECISION: D019
// DECISION: D047
pub mod input;
mod reassessment;
mod recovery;
mod reminder;
mod responses;
mod shell_guard;
mod skill_requirements;
#[cfg(test)]
mod tests;
mod tools;
mod transcript;

use self::input::{paths, target, text};
use self::responses::{Event, context};
use self::shell_guard::Report;
use self::skill_requirements::Answer;
use self::tools::Tool;
use crate::project_config::{Context, RouteEvent};
use crate::shared::calling_agent::Agent;
use crate::shared::console;
use crate::shared::diagnostics::{Force, SkillCall, explanation, proposal};
use crate::{change_delivery, project_memory};
use anyhow::{Result, bail};
pub use reassessment::stated_reassessment;
pub use responses::deny;
use serde_json::Value;
use std::path::{Path, PathBuf};

// DECISION: D230
const RENEWING_SOURCES: [&str; 3] = ["startup", "clear", "compact"];

// DECISION: D062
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
pub fn dispatch(root: &Path, event: &Value, agent: Agent) -> Result<Option<Value>> {
    let invalid_event = !event.is_object();
    if invalid_event {
        bail!("expected a hook event object");
    }
    let mut configured = match Context::load(root) {
        Ok(configured) => configured,
        Err(error) => return Ok(recovery::respond(root, agent, event, &error)),
    };
    configured.caller.agent = Some(agent);
    match text(event, "hook_event_name") {
        "SessionStart" => session_start(root, event, &configured),
        "PreToolUse" => tool_event(root, event, &configured),
        _ => Ok(None),
    }
}
fn tool_event(root: &Path, event: &Value, configured: &Context) -> Result<Option<Value>> {
    let tool = tools::classify(event);
    let awaited = tool
        .waits_for_compaction()
        .then(|| compaction_refusal(configured))
        .flatten();
    if let Some(refusal) = awaited {
        return Ok(Some(refusal));
    }
    match tool {
        Tool::Shell => shell_event(event, configured),
        Tool::Edit => edit_event(root, event, configured),
        Tool::Passive | Tool::Compact => Ok(None),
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
fn session_start(root: &Path, event: &Value, configured: &Context) -> Result<Option<Value>> {
    let memory = root.join(&configured.config.paths.memory);
    let full = introduced(configured);
    let briefing = project_memory::briefing(&memory);
    let mut message = format!(
        "{briefing}\n\nResume from {state} and {work}. Compare the recorded task, VAC, checks, blockers, and next action with current Git status, diff, and recent commits before acting. State may be stale after an interruption; current contracts and Git take precedence. Missing State is a recovery task, not evidence that previous work completed.\n\n{full}",
        state = memory.join("State.md").display(),
        work = resumed(configured, &memory).display(),
    );
    if let Some(failure) = lift_compaction(event, configured) {
        message.push_str(&format!("\n\n{failure}"));
    }
    // DECISION: D246
    let mode = match configured.mode() {
        Ok(mode) => {
            message.push_str(&format!("\n\nAgentRig is in {}.", mode.described()));
            Some(mode)
        }
        Err(error) => {
            message.push_str(&format!("\n\n{}", mode_failure(&error)));
            None
        }
    };
    let hooks = &configured.config.hooks;
    let stateful = hooks.reminder.is_some() || !hooks.routes.is_empty();
    let started = stateful
        .then(|| reminder::start_at(event, &state_directory(configured)?, mode))
        .transpose();
    if let Err(error) = started {
        console::stderr(format!("session reminder state: {error}"));
        message.push_str(&format!("\n\n{}", state_failure(configured, &error)));
    }
    Ok(Some(context(Event::SessionStart, &message)))
}
// DECISION: D242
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
fn shell_event(event: &Value, configured: &Context) -> Result<Option<Value>> {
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
    let opaque = shell.catalog.as_deref().is_some_and(|name| {
        configured
            .config
            .commands
            .get(name)
            .is_some_and(|command| !command.access.read_only())
    });
    let mut found = Vec::new();
    if opaque {
        // DECISION: D196
        found.extend(match shell.written {
            Some(paths) => skill_requirements::writes(configured, &paths),
            None => skill_requirements::events(configured, RouteEvent::Shell, "opaque shell write"),
        });
    }
    if shell.check {
        found.extend(skill_requirements::events(
            configured,
            RouteEvent::Check,
            "VAC check entry",
        ));
    }
    let demand = Demand {
        found,
        report: shell.report,
        reminding: Reminding::Suppressed,
    };
    respond(event, configured, demand)
}
fn edit_event(root: &Path, event: &Value, configured: &Context) -> Result<Option<Value>> {
    let paths: Vec<_> = paths(event)
        .iter()
        .filter_map(|path| target(root, event, path))
        .collect();
    if let Some(refusal) = protected(configured, &paths) {
        return Ok(Some(refusal));
    }
    let demand = Demand {
        found: skill_requirements::edits(configured, &paths)?,
        report: None,
        reminding: Reminding::Active,
    };
    respond(event, configured, demand)
}
// DECISION: D213
fn protected(configured: &Context, paths: &[PathBuf]) -> Option<Value> {
    let unnamed = paths.is_empty();
    if unnamed {
        return None;
    }
    // DECISION: D246
    let mode = match configured.mode() {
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
    report: Option<Report>,
    reminding: Reminding,
}
// DECISION: D047
// DECISION: D247
fn respond(event: &Value, configured: &Context, demand: Demand) -> Result<Option<Value>> {
    let Demand {
        found,
        report,
        reminding,
    } = demand;
    let reader = skill_requirements::Reader::of(event);
    let answer = match reminder::open(event, &state_directory(configured)?) {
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
            if let Err(error) = session.save() {
                console::stderr(format!("complexity reminder: {error}"));
                answer.discipline = None;
                answer.notes.push(state_failure(configured, &error));
            }
            answer
        }
        Err(error) => {
            console::stderr(format!("complexity reminder: {error}"));
            Answer {
                discipline: None,
                found,
                notes: vec![state_failure(configured, &error)],
            }
        }
    };
    Ok(answer.output(configured, text(event, "tool_name")))
}
// DECISION: D249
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
    let mode = match configured.mode() {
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
fn mode_failure(error: &anyhow::Error) -> String {
    format!(
        "AgentRig could not read the mode the user switched: {error:#}. It refuses calls that change protected files; ask the user to switch the mode again with `just master` or `just slave`."
    )
}
fn state_directory(configured: &Context) -> Result<PathBuf> {
    Ok(configured
        .path(&configured.config.paths.runtime)?
        .join("reminders"))
}
fn state_failure(configured: &Context, error: &anyhow::Error) -> String {
    format!(
        "Hook session state unavailable: {error}. Ask the user to repair the state storage at {} or the hook transcript_path. Until then a call that needs a required skill stops every time, because no skill reading can be recorded; calls without one proceed.",
        configured
            .root
            .join(&configured.config.paths.runtime)
            .join("reminders")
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
