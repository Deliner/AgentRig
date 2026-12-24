use super::input_fingerprint;
use super::record::read;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use serde_json::{Value, json};

pub fn resume(context: &Context) -> Value {
    match observed(context) {
        Ok(value) => value,
        Err(error) => json!({"status": "unavailable", "error": format!("{error:#}")}),
    }
}

fn observed(context: &Context) -> Result<Value> {
    let path = fs::relative(&context.root, &context.config.paths.runtime)?.join("checks.json");
    let Some(record) = read(&path)? else {
        return Ok(json!({"status": "absent"}));
    };
    let revision = input_fingerprint::head(&context.root)?;
    let worktree =
        input_fingerprint::fingerprint(context, &context.root, input_fingerprint::Tree::Working)?;
    let revision_matches = revision.is_some() && revision == record.revision;
    let content_matches = worktree == record.fingerprint;
    let index_matches = record
        .index_fingerprint()
        .map(|saved| input_fingerprint::index(&context.root).map(|current| current == saved))
        .transpose()?;
    let unchanged = revision_matches && content_matches && index_matches.unwrap_or(true);
    let current = unchanged && record.status == "completed";
    let full_run = record.only.is_none() && !record.selective;
    let full_gate_passed = current && full_run && record.code == Some(0);
    Ok(
        json!({"last_run": record, "revision_matches": revision_matches, "worktree_matches": content_matches, "index_matches": index_matches,
        "current": current, "full_gate_passed": full_gate_passed}),
    )
}

pub fn report(context: &Context) -> Result<()> {
    let value = resume(context);
    console::stdout(format!(
        "Check evidence: {}",
        serde_json::to_string(&value)?
    ));
    let results = value.pointer("/last_run/results").and_then(Value::as_array);
    for result in results.into_iter().flatten() {
        let repeated = result["consecutive_failures"].as_u64().unwrap_or_default() >= 2;
        if repeated {
            console::stdout(format!(
                "Repeated check failure [{id}]: {attempts} attempts. Guidance presented: {skill}. RERUN: {rerun}. Compare actual failures and revise guidance if applying it did not help; this does not prove the skill was read or the root cause repeated.",
                id = result["id"].as_str().unwrap_or_default(),
                attempts = result["consecutive_failures"],
                skill = context
                    .caller
                    .skill(result["skill"].as_str().unwrap_or_default()),
                rerun = result["rerun"].as_str().unwrap_or_default()
            ));
        }
    }
    Ok(())
}
