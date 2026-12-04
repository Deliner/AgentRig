// DECISION: D249
use super::input::{self, text};
use super::reminder::{self, OWED, Refresh, Schedule};
use super::skill_requirements::Reader;
use super::transcript;
use crate::project_config::Context;
use crate::shared::diagnostics::{Force, SkillCall, explanation};
use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

const PREFIX: &str = "Reassessed:";
const THEN: &str = "write in your reply a line `Reassessed: <what you reassessed>` and retry the call; where the conversation record lags behind the call, the next retry passes";

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Reading {
    Awaited,
    Settled,
}

#[derive(Serialize, Deserialize)]
struct Obligation {
    refresh: Refresh,
    reading: Reading,
    offset: u64,
    call: String,
}

impl Obligation {
    fn opened(event: &Value, refresh: Refresh) -> Result<Self> {
        let reading = match refresh {
            Refresh::Attention => Reading::Settled,
            Refresh::Full => Reading::Awaited,
        };
        Ok(Self {
            refresh,
            reading,
            offset: end(event)?,
            call: text(event, "tool_use_id").to_owned(),
        })
    }

    fn met(&self, event: &Value) -> Result<bool> {
        match self.reading {
            Reading::Awaited => Ok(false),
            Reading::Settled => {
                let path = recording(event)?;
                let said = transcript::last_said(&path, self.offset, &self.call)?;
                Ok(said.is_some_and(|said| said.lines().any(reassesses)))
            }
        }
    }
}

fn reassesses(line: &str) -> bool {
    line.strip_prefix(PREFIX)
        .is_some_and(|what| !what.trim().is_empty())
}

fn recording(event: &Value) -> Result<std::path::PathBuf> {
    transcript::recording(event).context("the hook event names no transcript_path")
}

fn end(event: &Value) -> Result<u64> {
    transcript::length(&recording(event)?)
}

fn owed(state: &Value, reader: Reader<'_>) -> Result<Option<Obligation>> {
    let stored = &state[OWED][reader.agent()];
    let absent = stored.is_null();
    if absent {
        return Ok(None);
    }
    serde_json::from_value(stored.clone())
        .map(Some)
        .context("read the owed reassessment")
}

fn keep(state: &mut Value, reader: Reader<'_>, owed: Option<&Obligation>) {
    state[OWED][reader.agent()] = json!(owed);
}

pub fn checkpoint(
    event: &Value,
    configured: &Context,
    state: &mut Value,
) -> Result<Option<String>> {
    let Some(path) = &configured.config.hooks.reminder else {
        return Ok(None);
    };
    let schedule = Schedule::read(&input::object(&configured.path(path)?))?;
    let observed = schedule.observe(event, state);
    let reader = Reader::of(event);
    if let Some(pending) = owed(state, reader)? {
        let message = demand(configured, &schedule, pending.refresh);
        return Ok(match observed.and_then(|()| pending.met(event)) {
            Ok(true) => {
                keep(state, reader, None);
                None
            }
            Ok(false) => Some(message),
            Err(error) => Some(format!(
                "{message}\n\nThe line cannot be checked: {error:#}."
            )),
        });
    }
    observed?;
    let Some(refresh) = schedule.due(event, state) else {
        return Ok(None);
    };
    keep(state, reader, Some(&Obligation::opened(event, refresh)?));
    Ok(Some(demand(configured, &schedule, refresh)))
}

// DECISION: D249
pub fn refreshed(
    event: &Value,
    configured: &Context,
    state: &mut Value,
    skill: &Path,
) -> Result<()> {
    let Some(discipline) = &configured.config.hooks.discipline_skill else {
        return Ok(());
    };
    let other = configured.path(discipline)? != skill;
    if other {
        return Ok(());
    }
    let reader = Reader::of(event);
    let Some(mut pending) = owed(state, reader)? else {
        return Ok(());
    };
    match pending.refresh {
        Refresh::Attention => {}
        Refresh::Full => {
            pending.reading = Reading::Settled;
            pending.offset = end(event)?;
            pending.call = text(event, "tool_use_id").to_owned();
            keep(state, reader, Some(&pending));
        }
    }
    Ok(())
}

fn demand(configured: &Context, schedule: &Schedule, refresh: Refresh) -> String {
    match refresh {
        Refresh::Attention => format!("{}\n\nDo: {THEN}.", schedule.attention_message()),
        Refresh::Full => {
            let discipline = configured.config.hooks.discipline_skill.as_ref();
            let calls: Vec<SkillCall> = discipline
                .map(|skill| SkillCall::of(&configured.caller.skill(skill)))
                .into_iter()
                .collect();
            let then = format!("apply the whole skill to the current approach, then {THEN}");
            let explained = explanation(&calls, Force::Stop, &then);
            format!("{marker}\n\n{explained}", marker = reminder::FULL)
        }
    }
}
