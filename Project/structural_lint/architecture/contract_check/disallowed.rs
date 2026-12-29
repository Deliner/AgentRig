use crate::structural_lint::architecture::contract_rules::Issue;
use crate::structural_lint::architecture::extraction::PropagatedCall;
use crate::structural_lint::architecture::rust_semantics::{STANDARD, is_language};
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

#[derive(Clone, Copy)]
pub(super) struct Named<'n> {
    pub owner: Option<&'n str>,
    pub path: &'n str,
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

    pub fn check(&self, file: &Path, line: usize, named: Named<'_>) -> Option<Issue> {
        let mut entries = self.entries.iter();
        let (entry, path) = entries.find_map(|(entry, allowed)| {
            let banned = !allowed.is_match(file);
            let path = banned.then(|| banned_by(entry, named)).flatten()?;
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

fn banned_by(entry: &Disallowed, named: Named<'_>) -> Option<String> {
    let owner = entry.path.split("::").next()?;
    let language = is_language(owner);
    let below = named
        .path
        .strip_prefix(if language { STANDARD } else { owner })?;
    let path = format!("{owner}{below}");
    let rest = path.strip_prefix(&entry.path)?;
    let under = rest.is_empty() || rest.starts_with("::");
    let whole_crate = language && owner == entry.path;
    let named_by_owner = !whole_crate || named.owner == Some(owner);
    let banned = under && named_by_owner;
    banned.then_some(path)
}
