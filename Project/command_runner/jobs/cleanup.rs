use super::job::owner;
use super::stored_jobs::Record;
use super::{group, stop, stored_jobs};
use crate::settings_model::project_model::{Context, Lifetime};
use anyhow::{Context as _, Result};
use serde_json::{Value, json};
use std::path::Path;

pub fn run(context: &Context, branch: Option<&str>) -> Result<Value> {
    let owner = owner().context("cleanup requires WORKER_OWNER or an agent session identity")?;
    let mut stopped = Vec::new();
    let mut retained = Vec::new();
    let mut errors = Vec::new();
    let enclosing = std::env::var("WORKER_PARENT_RUN").ok();
    for record in stored_jobs::list(&context.runtime)? {
        let selected = record.owner == owner
            && branch.is_none_or(|branch| record.branch.as_deref() == Some(branch))
            && enclosing.as_deref() != Some(record.run_id.as_str());
        let outside = !selected;
        if outside {
            continue;
        }
        let finished = !record.background && record.finished.is_some();
        if finished {
            continue;
        }
        if let Some(reason) = retention(&context.root, &record) {
            retained.push(json!({"run_id": record.run_id, "reason": reason}));
            continue;
        }
        match stop::run(context, &record.run_id) {
            Ok(()) => stopped.push(record.run_id),
            Err(error) => errors.push(json!({"run_id": record.run_id, "error": error.to_string()})),
        }
    }
    Ok(
        json!({"owner": owner, "branch": branch, "stopped": stopped, "retained": retained, "errors": errors}),
    )
}
fn retention(root: &Path, record: &Record) -> Option<String> {
    let elsewhere = record.project != root;
    if elsewhere {
        let project = record.project.display();
        return Some(format!("run of the project in {project}"));
    }
    let reason = match (record.lifetime, record.background, &record.group) {
        (Lifetime::Shared, _, _) => "shared service",
        (_, false, _) => "uncontained run; inspect manually",
        (_, true, Some(leader)) if group::current(leader) => "cleanup caller",
        _ => return None,
    };
    Some(reason.to_owned())
}
