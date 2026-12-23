// DECISION: D261
use super::sides::{Lists, Sides, identity};
use serde_json::Value;

pub(super) fn weakened(sides: Sides<'_>) -> Vec<String> {
    let Some(Lists { committed, staged }) = sides.lists() else {
        return vec!["rules".to_owned()];
    };
    let rules = committed.iter();
    let kept = rules.flat_map(|rule| loosened(rule, staged));
    let known = |rule: &&Value| {
        let id = rule.get("id");
        committed.iter().any(|found| found.get("id") == id)
    };
    let brought = staged.iter().filter(|rule| !known(rule));
    kept.chain(brought.filter_map(exempting)).collect()
}

fn exempting(rule: &Value) -> Option<String> {
    let external = rule.get("architecture")?.get("external")?;
    let declared = !external.is_null();
    declared.then(|| format!("rules.{}.architecture.external", identity(rule)))
}

fn loosened(rule: &Value, staged: &[Value]) -> Vec<String> {
    let name = format!("rules.{}", identity(rule));
    let id = rule.get("id");
    let Some(successor) = staged.iter().find(|found| found.get("id") == id) else {
        return vec![name];
    };
    let sides = Sides {
        committed: Some(rule),
        staged: Some(successor),
    };
    let fields = sides.loosened(|key, field| match key {
        "warning" | "error" => field.committed.is_none() || field.lowered(),
        "level" => raised(field),
        "exclude" => field.shrunk(),
        "empty" => true,
        "enabled" => enabled(field),
        "overrides" => super::overrides::tightened(rule, field),
        "architecture" => field.each_field(super::dependency_settings::tightened),
        _ => field.unchanged(),
    });
    fields
        .into_iter()
        .map(|field| format!("{name}.{field}"))
        .collect()
}

fn raised(sides: Sides<'_>) -> bool {
    let committed = sides.committed.and_then(rank);
    match (committed, sides.staged.and_then(rank)) {
        (Some(committed), Some(staged)) => staged >= committed,
        _ => sides.unchanged(),
    }
}

fn rank(level: &Value) -> Option<u8> {
    match level.as_str() {
        Some("warning") => Some(1),
        Some("error") => Some(2),
        _ => None,
    }
}

fn enabled(sides: Sides<'_>) -> bool {
    let disabled = sides.staged == Some(&Value::Bool(false));
    !disabled || sides.unchanged()
}
