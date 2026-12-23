// DECISION: D261
use super::sides::{Lists, Sides, identity};
use serde_json::{Value, json};

pub(super) fn weakened(sides: Sides<'_>) -> Vec<String> {
    let Some(Lists { committed, staged }) = sides.lists() else {
        return vec!["checks".to_owned()];
    };
    let lints = |check: &&Value| check.get("kind") == Some(&json!("lint"));
    committed
        .iter()
        .filter(lints)
        .flat_map(|check| loosened(check, staged))
        .collect()
}

fn loosened(check: &Value, staged: &[Value]) -> Vec<String> {
    let name = format!("checks.{}", identity(check));
    let same = |found: &&Value| {
        ["id", "kind"]
            .iter()
            .all(|key| found.get(key) == check.get(key))
    };
    let Some(successor) = staged.iter().find(same) else {
        return vec![name];
    };
    let sides = Sides {
        committed: Some(check),
        staged: Some(successor),
    };
    let fields = sides.loosened(|key, field| match key {
        "include" => widened(field),
        "warning" => field.staged != Some(&Value::Bool(true)) || field.unchanged(),
        _ => true,
    });
    fields
        .into_iter()
        .map(|field| format!("{name}.{field}"))
        .collect()
}

fn widened(include: Sides<'_>) -> bool {
    let everything = json!(["**"]);
    let whole = Some(&everything);
    Sides {
        committed: include.committed.or(whole),
        staged: include.staged.or(whole),
    }
    .grown()
}
