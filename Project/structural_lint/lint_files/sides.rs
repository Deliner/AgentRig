// DECISION: D261
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(super) struct Sides<'a> {
    pub(super) committed: Option<&'a Value>,
    pub(super) staged: Option<&'a Value>,
}

impl<'a> Sides<'a> {
    pub(super) fn field(self, key: &str) -> Self {
        let present = |side: Option<&'a Value>| {
            let found = side.and_then(|value| value.get(key));
            found.filter(|found| !found.is_null())
        };
        Self {
            committed: present(self.committed),
            staged: present(self.staged),
        }
    }

    pub(super) fn unchanged(self) -> bool {
        self.committed == self.staged
    }

    pub(super) fn each_field(self, holds: impl Fn(&str, Self) -> bool) -> bool {
        self.loosened(holds).is_empty()
    }

    pub(super) fn loosened(self, holds: impl Fn(&str, Self) -> bool) -> Vec<String> {
        let (Some(Value::Object(committed)), Some(Value::Object(staged))) =
            (self.committed, self.staged)
        else {
            let changed = !self.unchanged();
            return changed.then(|| "value".to_owned()).into_iter().collect();
        };
        let keys: BTreeSet<&String> = committed.keys().chain(staged.keys()).collect();
        keys.into_iter()
            .filter(|key| !holds(key, self.field(key)))
            .cloned()
            .collect()
    }

    pub(super) fn lists(self) -> Option<Lists<'a>> {
        Some(Lists {
            committed: listed(self.committed)?,
            staged: listed(self.staged)?,
        })
    }

    pub(super) fn shrunk(self) -> bool {
        match self.lists() {
            Some(Lists { committed, staged }) => staged.iter().all(|item| committed.contains(item)),
            None => self.unchanged(),
        }
    }

    pub(super) fn grown(self) -> bool {
        Self {
            committed: self.staged,
            staged: self.committed,
        }
        .shrunk()
    }

    pub(super) fn lowered(self) -> bool {
        let committed = self.committed.and_then(Value::as_u64);
        match (committed, self.staged.and_then(Value::as_u64)) {
            (Some(committed), Some(staged)) => staged <= committed,
            _ => self.unchanged(),
        }
    }
}

pub(super) struct Lists<'a> {
    pub(super) committed: &'a [Value],
    pub(super) staged: &'a [Value],
}

pub(super) fn identity(entry: &Value) -> &str {
    let id = entry.get("id").and_then(Value::as_str);
    id.unwrap_or("unnamed")
}

fn listed(side: Option<&Value>) -> Option<&[Value]> {
    match side {
        None => Some(&[]),
        Some(value) => value.as_array().map(Vec::as_slice),
    }
}
