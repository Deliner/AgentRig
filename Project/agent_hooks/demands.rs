use super::client_protocol::Received;
use super::client_protocol::deny;
use super::client_protocol::mode_failure;
use super::client_protocol::state_failure;
use super::marked_code::Mark;
use super::project_hooks;
use super::reassessment;
use super::reminder;
use super::skill_requirements;
use crate::agent_hooks::client_protocol::text;
use crate::agent_hooks::shell_guard::Report;
use crate::agent_hooks::skill_requirements::Answer;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(super) enum Reminding {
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

// DECISION: D280
pub(super) fn vetoed(configured: &Context, received: Received<'_>) -> Option<Value> {
    let refused = project_hooks::refusal(configured, received.raw);
    let tool = text(received.event, "tool_name");
    refused.map(|refusal| {
        deny(&format!(
            "AgentRig stopped this {tool} call before it ran: {refusal}"
        ))
    })
}

pub(super) struct Demand {
    pub(super) found: Vec<skill_requirements::Occurrence>,
    pub(super) marked: BTreeSet<Mark>,
    pub(super) report: Option<Report>,
    pub(super) reminding: Reminding,
}

// DECISION: D047
// DECISION: D247
pub(super) fn respond(
    received: Received<'_>,
    configured: &Context,
    demand: Demand,
) -> Result<Option<Value>> {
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
        answer.notes = vec![state_failure(configured, &error)];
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
                let outcome = reported(event, configured, session.state_mut(), &report);
                answer.notes.extend(outcome);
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
            reassessment::refreshed(event, configured, state, skill).map(|()| None)
        }
        Report::Record(id) => {
            let reader = skill_requirements::Reader::of(event);
            skill_requirements::record(state, reader, Path::new(id));
            Ok(None)
        }
        Report::Reassessment => reassessment::reassessed(event, configured, state).map(Some),
    };
    moved.unwrap_or_else(|error| Some(state_failure(configured, &error)))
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
pub(super) fn switched(configured: &Context, state: &mut Value) -> Option<String> {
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

// DECISION: D253
pub(super) fn state_directory(configured: &Context) -> Result<PathBuf> {
    Ok(crate::project_config::runtime_records::records(configured)?.join("reminders"))
}
