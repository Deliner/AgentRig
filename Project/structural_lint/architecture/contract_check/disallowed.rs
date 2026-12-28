use crate::structural_lint::architecture::contract_rules::Issue;
use crate::structural_lint::architecture::extraction::PropagatedCall;
use crate::structural_lint::rule_identities::Disallowed;
use anyhow::Result;
use globset::GlobSet;
use std::{collections::BTreeSet, path::Path};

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

    pub fn last_names(entries: &[Disallowed]) -> BTreeSet<String> {
        let names = entries
            .iter()
            .filter_map(|entry| entry.path.rsplit("::").next());
        names.map(str::to_owned).collect()
    }

    pub fn names(&self, external: &str) -> bool {
        let path = external.trim_start_matches("::");
        self.entries.iter().any(|(entry, _)| entry.path == path)
    }

    pub fn check(&self, file: &Path, line: usize, external: &str) -> Option<Issue> {
        let path = external.trim_start_matches("::");
        let (entry, _) = self
            .entries
            .iter()
            .find(|(entry, allowed)| names(entry, path) && !allowed.is_match(file))?;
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

fn names(entry: &Disallowed, path: &str) -> bool {
    path.strip_prefix(entry.path.as_str())
        .is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
}
