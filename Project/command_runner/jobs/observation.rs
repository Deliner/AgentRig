use super::background;
use super::group;
use super::job::now;
use super::pid_reuse_guard::Identity;
use super::stored_jobs;
use super::stored_jobs::Record;
use super::stored_jobs::directory;
use anyhow::Result;
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn list(runtime: &Path) -> Result<Vec<Value>> {
    stored_jobs::list(runtime)?
        .iter()
        .map(|record| Ok(observe(runtime, record)?.value))
        .collect()
}

pub(super) fn status(runtime: &Path, id: &str) -> Result<Value> {
    Ok(observe(runtime, &stored_jobs::load(runtime, id)?)?.value)
}

// DECISION: D287
pub fn finished(runtime: &Path) -> Result<Vec<PathBuf>> {
    let mut finished = Vec::new();
    for record in stored_jobs::list(runtime)? {
        let ended = observe(runtime, &record)?.state.ended();
        if ended {
            finished.push(directory(runtime).join(&record.run_id));
        }
    }
    Ok(finished)
}

#[derive(Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum JobState {
    Completed,
    Running,
    Orphaned,
    StartingOrFinishing,
    Interrupted,
    Stopping,
    Cancelled,
}

impl JobState {
    fn ended(self) -> bool {
        match self {
            Self::Completed | Self::Interrupted | Self::Cancelled => true,
            Self::Running | Self::Orphaned | Self::StartingOrFinishing | Self::Stopping => false,
        }
    }
}

struct Observation {
    state: JobState,
    value: Value,
}

fn observe(runtime: &Path, record: &Record) -> Result<Observation> {
    let observation = observe_once(runtime, record)?;
    match observation.state {
        JobState::Interrupted => {
            let latest = stored_jobs::load(runtime, &record.run_id)?;
            observe_once(runtime, &latest)
        }
        JobState::Completed
        | JobState::Running
        | JobState::Orphaned
        | JobState::StartingOrFinishing
        | JobState::Stopping
        | JobState::Cancelled => Ok(observation),
    }
}

fn observe_once(runtime: &Path, record: &Record) -> Result<Observation> {
    let child = record.child.as_ref().and_then(Identity::observe);
    let supervisor = record.supervisor.observe().is_some();
    let state = match (record.finished, child.is_some(), supervisor) {
        (Some(_), _, _) => JobState::Completed,
        (None, true, true) => JobState::Running,
        (None, true, false) => JobState::Orphaned,
        (None, false, true) => JobState::StartingOrFinishing,
        (None, false, false) => JobState::Interrupted,
    };
    let mut value = serde_json::to_value(record)?;
    value["state"] = json!(state);
    let finished = match record.finished {
        Some(seconds) => seconds,
        None => now()?,
    };
    value["age_seconds"] = json!(finished.saturating_sub(record.started));
    value["leader_resources"] = json!(child);
    value["containment"] = json!("process-group; detached descendants are not contained");
    let contained = record.background;
    if contained {
        return grouped(runtime, record, value);
    }
    Ok(Observation { state, value })
}

fn grouped(runtime: &Path, record: &Record, mut value: Value) -> Result<Observation> {
    let directory = directory(runtime).join(&record.run_id);
    let populated = record.group.as_ref().is_some_and(group::populated);
    let launching = record.group.is_none() && background::launcher_live(&directory)?;
    let stopped = directory.join("stop-requested").exists();
    let supervised = || record.supervisor.observe().is_some();
    let state = match (populated, stopped, record.finished) {
        (false, true, None) if launching => JobState::Stopping,
        (false, false, None) if launching => JobState::StartingOrFinishing,
        (true, true, _) => JobState::Stopping,
        (true, false, _) => JobState::Running,
        (false, true, _) => JobState::Cancelled,
        (false, false, Some(_)) => JobState::Completed,
        (false, false, None) if supervised() => JobState::StartingOrFinishing,
        _ => JobState::Interrupted,
    };
    value["state"] = json!(state);
    value["containment"] = json!("process group");
    value["group_observation"] = json!(record.group.as_ref().map(group::observe));
    Ok(Observation { state, value })
}
