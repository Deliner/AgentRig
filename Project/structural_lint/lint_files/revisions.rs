// DECISION: D261
use super::sides::Sides;
use crate::shared::vcs::Repository;
use anyhow::{Context as _, Result};
use serde_json::Value;
use std::path::Path;

pub fn only_tightens(repository: &Repository<'_>, relative: &Path) -> Result<bool> {
    let committed = settings(repository, "HEAD", relative)?;
    let staged = settings(repository, "", relative)?;
    let whole = Sides {
        committed: Some(&committed),
        staged: Some(&staged),
    };
    Ok(whole.each_field(|key, field| match key {
        "rules" => super::rules::every_rule_kept(field),
        "exclude" => field.shrunk(),
        _ => field.unchanged(),
    }))
}

pub fn keeps_lint_selected(repository: &Repository<'_>, project: &Path) -> Result<bool> {
    let committed = settings(repository, "HEAD", project)?;
    let staged = settings(repository, "", project)?;
    let whole = Sides {
        committed: Some(&committed),
        staged: Some(&staged),
    };
    let disabled = whole.field("capabilities").field("lint");
    let enabled = disabled.staged == Some(&Value::Bool(true));
    let kept_enabled = enabled || disabled.unchanged();
    let selected = whole.field("paths").field("lint").unchanged();
    Ok(selected && kept_enabled)
}

fn settings(repository: &Repository<'_>, revision: &str, relative: &Path) -> Result<Value> {
    let source = String::from_utf8(repository.read(revision, relative)?)?;
    crate::shared::strict_yaml::decode(&source)
        .with_context(|| format!("settings {revision}:{}", relative.display()))
}
