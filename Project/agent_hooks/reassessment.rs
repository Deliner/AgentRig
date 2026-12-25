use super::client_protocol;
// DECISION: D251
use super::reminder::{self, OWED, Refresh, Schedule};
use super::skill_requirements::Reader;
use crate::settings_model::diagnostics::named_skills::{Force, SkillCall, explanation};
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

const THEN: &str = "run `just reassess \"<what you reassessed>\"` and retry the call";
const LIFTED: &str =
    "This reassessment lifted the complexity checkpoint: retry the call it stopped.";
const NOTHING_TO_LIFT: &str = "No complexity checkpoint is waiting, so this reassessment lifted nothing. This is no error; the next checkpoint needs a reassessment of its own.";

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Owed {
    Attention,
    Unread,
    Read,
}

impl Owed {
    fn opened(refresh: Refresh) -> Self {
        match refresh {
            Refresh::Attention => Self::Attention,
            Refresh::Full => Self::Unread,
        }
    }

    fn refresh(self) -> Refresh {
        match self {
            Self::Attention => Refresh::Attention,
            Self::Unread | Self::Read => Refresh::Full,
        }
    }

    fn after_reading(self) -> Self {
        match self {
            Self::Attention => Self::Attention,
            Self::Unread | Self::Read => Self::Read,
        }
    }

    fn after_reassessment(self) -> Option<Self> {
        match self {
            Self::Attention | Self::Read => None,
            Self::Unread => Some(Self::Unread),
        }
    }
}

// DECISION: D251
pub fn stated_reassessment(args: &[String]) -> Result<()> {
    let blank = args.iter().all(|word| word.trim().is_empty());
    ensure!(
        !blank,
        "usage: reassess \"<what you reassessed>\"; a blank reassessment lifts no stop"
    );
    Ok(())
}

fn owed(state: &Value, reader: Reader<'_>) -> Result<Option<Owed>> {
    let stored = &state[OWED][reader.agent()];
    let absent = stored.is_null();
    if absent {
        return Ok(None);
    }
    serde_json::from_value(stored.clone())
        .map(Some)
        .context("read the owed reassessment")
}

fn keep(state: &mut Value, reader: Reader<'_>, owed: Option<Owed>) {
    state[OWED][reader.agent()] = json!(owed);
}

pub(super) fn checkpoint(
    event: &Value,
    configured: &Context,
    state: &mut Value,
) -> Result<Option<String>> {
    let Some(path) = &configured.config.hooks.reminder else {
        return Ok(None);
    };
    let schedule = Schedule::read(&client_protocol::object(&fs::relative(
        &configured.root,
        path,
    )?)?)?;
    let observed = schedule.observe(event, state);
    let reader = Reader::of(event);
    if let Some(pending) = owed(state, reader)? {
        let message = demand(configured, &schedule, pending.refresh());
        return Ok(Some(match observed {
            Ok(()) => message,
            Err(error) => format!("{message}\n\nThe context size cannot be read: {error:#}."),
        }));
    }
    observed?;
    let Some(refresh) = schedule.due(event, state) else {
        return Ok(None);
    };
    keep(state, reader, Some(Owed::opened(refresh)));
    Ok(Some(demand(configured, &schedule, refresh)))
}

// DECISION: D251
pub(super) fn reassessed(event: &Value, configured: &Context, state: &mut Value) -> Result<String> {
    let reader = Reader::of(event);
    let Some(pending) = owed(state, reader)? else {
        return Ok(NOTHING_TO_LIFT.to_owned());
    };
    let left = pending.after_reassessment();
    keep(state, reader, left);
    Ok(match left {
        None => LIFTED.to_owned(),
        Some(_) => still_owed(configured),
    })
}

fn still_owed(configured: &Context) -> String {
    let discipline = configured.config.hooks.discipline_skill.as_ref();
    let reading = discipline
        .map(|skill| SkillCall::of(&configured.caller.skill(skill)).command())
        .unwrap_or_default();
    format!("The complexity checkpoint still stands: run {reading} first, then {THEN}.")
}

pub(super) fn refreshed(
    event: &Value,
    configured: &Context,
    state: &mut Value,
    skill: &Path,
) -> Result<()> {
    let Some(discipline) = &configured.config.hooks.discipline_skill else {
        return Ok(());
    };
    let other = fs::relative(&configured.root, discipline)? != skill;
    if other {
        return Ok(());
    }
    let reader = Reader::of(event);
    if let Some(pending) = owed(state, reader)? {
        keep(state, reader, Some(pending.after_reading()));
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
