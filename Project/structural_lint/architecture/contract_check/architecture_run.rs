use super::dependency_rules::Edges;
use super::diagnostic::diagnostic;
use super::measurement::Measured;
use super::measurement::Sources;
use super::measurement::measure;
use super::scope::Scope;
use super::unused_externals::unused_externals;
use crate::structural_lint::actionable_findings::Diagnostic;
use crate::structural_lint::architecture::contract_rules::{self, Contracts, Loaded, Neighbours};
use crate::structural_lint::{rule_set::lint_config::Rule, targeting::inventory::Inventory};
use anyhow::Result;
use std::path::Path;

pub fn validate(rule: &Rule, inventory: &Inventory) -> Result<()> {
    Scope::new(rule, inventory).map(|_| ())
}

pub fn contains_directory(rule: &Rule, path: &Path, inventory: &Inventory) -> Result<bool> {
    Ok(Scope::new(rule, inventory)?.directories.contains(path))
}

pub fn edges(sources: Sources<'_>, rule: &Rule, directory: &Path) -> Result<Option<Neighbours>> {
    let unselected = !contains_directory(rule, directory, sources.inventory)?;
    if unselected {
        return Ok(None);
    }
    let measured = measure(sources, rule)?;
    let edges = measured.map(|measured| measured.analyzed.edges);
    Ok(edges.map(|edges| contract_rules::neighbours(&edges, directory)))
}

// DECISION: D225
#[derive(Default)]
pub struct Checked {
    pub findings: Vec<Diagnostic>,
    pub edges: Edges,
}

pub fn run(sources: Sources<'_>, rule: &Rule) -> Result<Checked> {
    let Some(Measured {
        root,
        scope,
        settings,
        mut issues,
        analyzed,
        open,
        visibility,
    }) = measure(sources, rule)?
    else {
        return Ok(Checked::default());
    };
    let loaded: Loaded = Contracts::load(&root, &scope.directories);
    issues.extend(loaded.issues);
    let contracts = loaded.contracts;
    issues.extend(contracts.check_inventory(&root, &scope.inventory));
    issues.extend(contracts.check_descriptions());
    issues.extend(analyzed.issues);
    issues.extend(unused_externals(settings, &scope, analyzed.used.as_ref()));
    issues.extend(contract_rules::cycles(&analyzed.edges));
    issues.extend(contract_rules::fan_out(&analyzed.edges, settings));
    issues.extend(contracts.check_coupling(&analyzed.edges));
    let findings = issues
        .into_iter()
        .map(|issue| diagnostic(rule, issue))
        .collect::<Result<_>>()?;
    let edges = Edges {
        dependencies: analyzed.edges,
        open,
        visibility,
    };
    Ok(Checked { findings, edges })
}
