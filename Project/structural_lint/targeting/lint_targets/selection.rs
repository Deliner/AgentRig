use super::threshold_overrides::{Selected, effective};
use crate::settings_model::paths::globs;
use crate::structural_lint::rule_set::lint_config::{Rule, extension_matches};
use crate::structural_lint::targeting::inventory::Inventory;
use anyhow::Result;
use globset::GlobSet;
use std::path::{Path, PathBuf};

pub fn select<'a>(rule: &Rule, inventory: &'a Inventory) -> Result<Vec<Selected<'a>>> {
    let disabled = !rule.enabled;
    if disabled {
        return Ok(Vec::new());
    }
    let selector = Selector::new(rule)?;
    let mut output = Vec::new();
    for path in measured(rule, inventory) {
        let selected = selector.reason(rule, path).is_none();
        if selected {
            output.push(effective(rule, path, &selector.overrides)?);
        }
    }
    Ok(output)
}

fn measured<'a>(rule: &Rule, inventory: &'a Inventory) -> Vec<&'a PathBuf> {
    let file_rule = rule.target == "file";
    if file_rule {
        inventory.files.iter().collect()
    } else {
        inventory.directories.keys().collect()
    }
}

pub fn entry_faults(rule: &Rule, inventory: &Inventory) -> Result<Vec<String>> {
    let disabled = !rule.enabled;
    if disabled {
        return Ok(Vec::new());
    }
    let paths = measured(rule, inventory);
    let mut faults = Vec::new();
    for entries in rule.entries() {
        let found = entries.faults(&paths)?;
        faults.extend(
            found
                .into_iter()
                .map(|fault| format!("{}: {fault}", rule.id)),
        );
    }
    Ok(faults)
}

pub struct Selector {
    include: GlobSet,
    exclude: GlobSet,
    overrides: Vec<GlobSet>,
}

impl Selector {
    pub fn overrides(&self) -> &[GlobSet] {
        &self.overrides
    }
    pub fn new(rule: &Rule) -> Result<Self> {
        Ok(Self {
            include: globs(&rule.include)?,
            exclude: globs(&rule.exclude)?,
            overrides: rule
                .overrides
                .iter()
                .map(|entry| globs(&entry.include))
                .collect::<Result<_>>()?,
        })
    }
    pub fn reason(&self, rule: &Rule, path: &Path) -> Option<&'static str> {
        let disabled = !rule.enabled;
        let outside = !self.include.is_match(path);
        let excluded = self.exclude.is_match(path);
        let extension = rule.target == "file" && !extension_matches(path, &rule.extensions);
        if disabled {
            return Some("disabled");
        }
        if outside {
            return Some("include does not match");
        }
        if excluded {
            return Some("rule exclude matches");
        }
        if extension {
            return Some("extension does not match");
        }
        None
    }
}
