// DECISION: D261
use super::sides::Sides;
use serde_json::Value;

pub(super) fn added(sides: Sides<'_>) -> Vec<String> {
    let mut known = listed(sides.committed);
    let mut added = listed(sides.staged);
    added.retain(|mark| {
        let Some(index) = known.iter().position(|found| found == mark) else {
            return true;
        };
        known.swap_remove(index);
        false
    });
    added
}

fn listed(side: Option<&Value>) -> Vec<String> {
    let mut found = Vec::new();
    if let Some(value) = side {
        collect(value, "settings", &mut found);
    }
    found
}

fn collect(value: &Value, owner: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            let owner = fields.get("id").and_then(Value::as_str).unwrap_or(owner);
            for (key, field) in fields {
                let mark = key == "empty";
                if mark {
                    let entries = field.as_array().into_iter().flatten();
                    found.extend(entries.map(|entry| format!("{owner}.empty {entry}")));
                } else {
                    collect(field, owner, found);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                collect(item, owner, found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}
