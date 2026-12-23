// DECISION: D261
use super::sides::{Lists, Sides};
use serde_json::Value;

const LEVELS: [&str; 2] = ["warning", "error"];

pub(super) fn tightened(rule: &Value, sides: Sides<'_>) -> bool {
    let Some(Lists { committed, staged }) = sides.lists() else {
        return sides.unchanged();
    };
    let mut remaining = staged.iter().peekable();
    let kept = committed.iter().enumerate().all(|(index, entry)| {
        let paired = |found: &&Value| {
            same_selection(Sides {
                committed: Some(entry),
                staged: Some(found),
            })
        };
        match remaining.next_if(paired) {
            Some(successor) => lowered(Sides {
                committed: Some(entry),
                staged: Some(successor),
            }),
            None => Removal {
                rule,
                earlier: &committed[..index],
            }
            .loses_nothing(entry),
        }
    });
    kept && remaining.next().is_none()
}

fn same_selection(sides: Sides<'_>) -> bool {
    let selectors = ["include", "extensions"];
    selectors.iter().all(|key| sides.field(key).unchanged())
}

fn lowered(sides: Sides<'_>) -> bool {
    sides.each_field(|key, field| match key {
        "warning" | "error" => field.lowered(),
        "empty" => true,
        _ => field.unchanged(),
    })
}

struct Removal<'a> {
    rule: &'a Value,
    earlier: &'a [Value],
}

impl Removal<'_> {
    fn loses_nothing(&self, entry: &Value) -> bool {
        LEVELS.iter().all(|level| {
            let Some(removed) = threshold(entry, level) else {
                return true;
            };
            let looser = |other: u64| other <= removed;
            let base = threshold(self.rule, level).is_some_and(looser);
            let mut earlier = self.earlier.iter();
            base && earlier.all(|other| threshold(other, level).is_none_or(looser))
        })
    }
}

fn threshold(entry: &Value, level: &str) -> Option<u64> {
    entry.get(level).and_then(Value::as_u64)
}
