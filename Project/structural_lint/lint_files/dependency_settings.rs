// DECISION: D261
use super::sides::{Lists, Sides};
use serde_json::Value;

pub(super) fn tightened(key: &str, sides: Sides<'_>) -> bool {
    match key {
        "disallowed" => every_prohibition_kept(sides),
        "fan_out" => sides.lowered(),
        _ => sides.unchanged(),
    }
}

fn every_prohibition_kept(sides: Sides<'_>) -> bool {
    let Some(Lists { committed, staged }) = sides.lists() else {
        return sides.unchanged();
    };
    committed.iter().all(|entry| kept(entry, staged))
}

fn kept(entry: &Value, staged: &[Value]) -> bool {
    let path = entry.get("path");
    let mut successors = staged.iter().filter(|found| found.get("path") == path);
    successors.any(|successor| {
        let sides = Sides {
            committed: Some(entry),
            staged: Some(successor),
        };
        sides.each_field(|key, field| match key {
            "allow" => field.shrunk(),
            "methods" => field.grown(),
            _ => field.unchanged(),
        })
    })
}
