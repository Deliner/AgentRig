// DECISION: D284
use anyhow::Result;
use std::fmt;
use toml::{Table, Value};

const REQUIRED: &str = include_str!("../../clippy.toml");
const STRICTER_WHEN_LOWER: &[&str] = &[
    "array-size-threshold",
    "cognitive-complexity-threshold",
    "enum-variant-name-threshold",
    "enum-variant-size-threshold",
    "future-size-threshold",
    "large-error-threshold",
    "literal-representation-threshold",
    "max-fn-params-bools",
    "max-include-file-size",
    "max-struct-bools",
    "max-trait-bounds",
    "pass-by-value-size-limit",
    "single-char-binding-names-threshold",
    "stack-size-threshold",
    "struct-field-name-threshold",
    "too-many-arguments-threshold",
    "too-many-lines-threshold",
    "type-complexity-threshold",
];
const STRICTER_WHEN_HIGHER: &[&str] = &[
    "max-suggested-slice-pattern-length",
    "min-ident-chars-threshold",
    "too-large-for-stack",
    "trivial-copy-size-limit",
    "unnecessary-box-size",
    "vec-box-size-threshold",
];

#[derive(Clone, Copy)]
pub struct Change {
    pub from: i64,
    pub to: i64,
}
impl Change {
    pub fn keeps_strictness(self, key: &str) -> bool {
        let Self { from, to } = self;
        let lowering = STRICTER_WHEN_LOWER.contains(&key);
        let stricter = if lowering {
            to < from
        } else {
            STRICTER_WHEN_HIGHER.contains(&key) && to > from
        };
        stricter || to == from
    }
}

pub struct Gap {
    pub key: String,
    pub required: Value,
    pub found: Option<Value>,
}
impl Gap {
    fn closed(&self) -> bool {
        let Some(found) = &self.found else {
            return false;
        };
        match (self.required.as_integer(), found.as_integer()) {
            (Some(from), Some(to)) => Change { from, to }.keeps_strictness(&self.key),
            _ => *found == self.required,
        }
    }
}
impl fmt::Display for Gap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            key,
            required,
            found,
        } = self;
        match found {
            Some(found) => write!(
                formatter,
                "{key} = {found} where AgentRig requires {required} or a stricter value"
            ),
            None => write!(formatter, "no {key}, which AgentRig sets to {required}"),
        }
    }
}

pub fn gaps(text: &str) -> Result<Vec<Gap>> {
    let present: Table = toml::from_str(text)?;
    let required: Table = toml::from_str(REQUIRED)?;
    let compared = required.into_iter().map(|(key, required)| Gap {
        found: present.get(&key).cloned(),
        key,
        required,
    });
    Ok(compared.filter(|gap| !gap.closed()).collect())
}
