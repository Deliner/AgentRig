use crate::structural_lint::architecture::contract_rules::Issue;
use crate::structural_lint::architecture::extraction::PropagatedCall;
use crate::structural_lint::architecture::rust_semantics::shown_owner;
use crate::structural_lint::rule_identities::Disallowed;
use anyhow::Result;
use globset::GlobSet;
use std::{collections::BTreeSet, path::Path};

#[derive(Clone, Copy)]
pub(super) struct Rules<'a> {
    pub policy: &'a Policy<'a>,
    // DECISION: D146
    pub test_code: &'a GlobSet,
}

// DECISION: D105
pub(super) struct Policy<'a> {
    entries: Vec<(&'a Disallowed, GlobSet)>,
}

impl<'a> Policy<'a> {
    pub fn new(entries: &'a [Disallowed]) -> Result<Self> {
        let entries = entries
            .iter()
            .map(|entry| Ok((entry, crate::settings_model::paths::globs(&entry.allow)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { entries })
    }

    pub fn paths(entries: &[Disallowed]) -> BTreeSet<String> {
        entries.iter().map(|entry| entry.path.clone()).collect()
    }

    pub fn check(&self, file: &Path, line: usize, external: &str) -> Option<Issue> {
        let external = external.trim_start_matches("::");
        let mut entries = self.entries.iter();
        let (entry, path) = entries.find_map(|(entry, allowed)| {
            let banned = !allowed.is_match(file);
            let path = banned.then(|| named_by(entry, external)).flatten()?;
            Some((entry, path))
        })?;
        Some(Issue {
            path: file.into(),
            line: Some(line),
            message: format!(
                "`{path}` is disallowed here: {reason}; use {replacement}",
                reason = entry.reason,
                replacement = entry.replacement
            ),
        })
    }

    pub fn methods(&self, file: &Path, calls: &[PropagatedCall]) -> Vec<Issue> {
        calls
            .iter()
            .filter_map(|call| self.method(file, call))
            .collect()
    }

    fn method(&self, file: &Path, call: &PropagatedCall) -> Option<Issue> {
        let (entry, _) = self.entries.iter().find(|(entry, allowed)| {
            entry.methods.contains(&call.method) && !allowed.is_match(file)
        })?;
        Some(Issue {
            path: file.into(),
            line: Some(call.line),
            message: format!(
                "`.{method}()` with its error propagated is disallowed here: {reason}; use {replacement}",
                method = call.method,
                reason = entry.reason,
                replacement = entry.replacement
            ),
        })
    }
}

fn named_by(entry: &Disallowed, external: &str) -> Option<String> {
    let owner = entry.path.split("::").next()?;
    let mut owners = [owner, shown_owner(owner)].into_iter();
    let below = owners.find_map(|owner| external.strip_prefix(owner))?;
    let path = format!("{owner}{below}");
    let rest = path.strip_prefix(&entry.path)?;
    let banned = rest.is_empty() || rest.starts_with("::");
    banned.then_some(path)
}
