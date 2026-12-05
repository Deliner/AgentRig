// DECISION: D261
use super::sides::{Lists, Sides};
use serde_json::Value;

pub(super) fn every_rule_kept(sides: Sides<'_>) -> bool {
    let Some(Lists { committed, staged }) = sides.lists() else {
        return false;
    };
    committed.iter().all(|rule| kept(rule, staged))
}

fn kept(rule: &Value, staged: &[Value]) -> bool {
    let id = rule.get("id");
    let Some(successor) = staged.iter().find(|found| found.get("id") == id) else {
        return false;
    };
    let sides = Sides {
        committed: Some(rule),
        staged: Some(successor),
    };
    sides.each_field(|key, field| match key {
        "warning" | "error" => field.committed.is_none() || field.lowered(),
        "level" => raised(field),
        "exclude" => field.shrunk(),
        "enabled" => enabled(field),
        "overrides" => super::overrides::tightened(rule, field),
        "architecture" => field.each_field(super::dependency_settings::tightened),
        _ => field.unchanged(),
    })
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
