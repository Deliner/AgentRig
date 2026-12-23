// DECISION: D261
use super::sides::Sides;
use crate::structural_lint::clippy_settings::{Change, Gap, gaps};
use serde_json::Value;

const FORBIDDING: [&str; 3] = [
    "disallowed-macros",
    "disallowed-methods",
    "disallowed-types",
];

pub(super) struct Settings {
    values: Value,
    gaps: Vec<Gap>,
}
impl Settings {
    pub(super) fn read(text: &str) -> Option<Self> {
        Some(Self {
            values: toml::from_str(text).ok()?,
            gaps: gaps(text).ok()?,
        })
    }
    fn lacks(&self, key: &str) -> bool {
        self.gaps.iter().any(|gap| gap.key == key)
    }
}

pub(super) struct Revisions {
    pub(super) committed: Settings,
    pub(super) staged: Settings,
}
impl Revisions {
    pub(super) fn weakened(&self) -> Vec<String> {
        let whole = Sides {
            committed: Some(&self.committed.values),
            staged: Some(&self.staged.values),
        };
        whole.loosened(|key, field| {
            let completed = self.committed.lacks(key) && !self.staged.lacks(key);
            completed || tightened(key, field)
        })
    }
}

fn tightened(key: &str, field: Sides<'_>) -> bool {
    let forbids = FORBIDDING.contains(&key);
    if forbids {
        return field.grown();
    }
    let committed = field.committed.and_then(Value::as_i64);
    match (committed, field.staged.and_then(Value::as_i64)) {
        (Some(from), Some(to)) => Change { from, to }.keeps_strictness(key),
        _ => field.unchanged(),
    }
}
