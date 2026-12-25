use super::diagnostic::diagnostic;
use crate::structural_lint::actionable_findings::Diagnostic;
use crate::structural_lint::architecture::contract_rules::{
    self, Boundaries, Dependency, Issue, own_uses,
};
use crate::structural_lint::rule_set::lint_config::Rule;
use crate::structural_lint::targeting::{inventory::Inventory, lint_targets};
use anyhow::Result;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

// DECISION: D225
#[derive(Default)]
pub struct Edges {
    pub(super) dependencies: Vec<Dependency>,
    pub(super) open: BTreeSet<PathBuf>,
    pub(super) visibility: Vec<Issue>,
}

impl Edges {
    pub fn append(&mut self, mut more: Edges) {
        self.dependencies.append(&mut more.dependencies);
        self.open.append(&mut more.open);
        self.visibility.append(&mut more.visibility);
    }
}

// DECISION: D225
pub fn file_cycles(rule: &Rule, edges: &Edges, inventory: &Inventory) -> Result<Vec<Diagnostic>> {
    let directories = targets(rule, inventory)?;
    let cycles = contract_rules::file_cycles(&edges.dependencies, &directories);
    findings(rule, cycles)
}

// DECISION: D227
pub fn entry_uses(rule: &Rule, edges: &Edges, inventory: &Inventory) -> Result<Vec<Diagnostic>> {
    let directories = targets(rule, inventory)?;
    findings(rule, own_uses(&edges.dependencies, &directories))
}

pub fn entry_bypasses(
    rule: &Rule,
    edges: &Edges,
    inventory: &Inventory,
) -> Result<Vec<Diagnostic>> {
    let directories = targets(rule, inventory)?;
    let boundaries = Boundaries::new(&edges.open, &inventory.files);
    findings(rule, boundaries.bypasses(&edges.dependencies, &directories))
}

// DECISION: D225
pub fn unopened_pubs(rule: &Rule, edges: &Edges, inventory: &Inventory) -> Result<Vec<Diagnostic>> {
    let files = targets(rule, inventory)?;
    let selected = edges
        .visibility
        .iter()
        .filter(|issue| files.contains(issue.path.as_path()));
    findings(rule, selected.cloned().collect())
}

fn targets<'i>(rule: &Rule, inventory: &'i Inventory) -> Result<BTreeSet<&'i Path>> {
    let selected = lint_targets::select(rule, inventory)?;
    Ok(selected.iter().map(|target| target.path).collect())
}

fn findings(rule: &Rule, issues: Vec<Issue>) -> Result<Vec<Diagnostic>> {
    let distinct: BTreeSet<Issue> = issues.into_iter().collect();
    distinct
        .into_iter()
        .map(|issue| diagnostic(rule, issue))
        .collect()
}
