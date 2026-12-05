mod analysis;
mod dependency_rules;
mod diagnostic;
mod disallowed;
mod scope;

use super::contract_rules::{self, Contracts, Dependency, Issue, Loaded, Neighbours, Rooted};
use super::extraction::References;
use crate::shared::paths::globs;
use crate::structural_lint::actionable_findings::Diagnostic;
use crate::structural_lint::rule_identities::{PYTHON_SEED, RUST_SEED, Settings};
use crate::structural_lint::{
    rule_set::lint_config::Rule,
    targeting::{file_discovery, inventory::Inventory},
};
use anyhow::Result;
pub use dependency_rules::{Edges, entry_bypasses, entry_uses, file_cycles};
use diagnostic::diagnostic;
use scope::Scope;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub fn validate(rule: &Rule, inventory: &Inventory) -> Result<()> {
    Scope::new(rule, inventory).map(|_| ())
}

pub fn contains_directory(rule: &Rule, path: &Path, inventory: &Inventory) -> Result<bool> {
    Ok(Scope::new(rule, inventory)?.directories.contains(path))
}

// DECISION: D143
pub fn edges(
    directory: Rooted<'_>,
    rule: &Rule,
    inventory: &Inventory,
) -> Result<Option<Neighbours>> {
    let unselected = !contains_directory(rule, directory.path, inventory)?;
    if unselected {
        return Ok(None);
    }
    let measured = measure(directory.root, rule, inventory)?;
    let edges = measured.map(|measured| measured.analyzed.edges);
    Ok(edges.map(|edges| contract_rules::neighbours(&edges, directory.path)))
}

struct Measured<'r> {
    root: PathBuf,
    scope: Scope,
    settings: &'r Settings,
    issues: Vec<Issue>,
    analyzed: Analysis,
    open: BTreeSet<PathBuf>,
}

// DECISION: D143
fn measure<'r>(root: &Path, rule: &'r Rule, inventory: &Inventory) -> Result<Option<Measured<'r>>> {
    let scope = Scope::new(rule, inventory)?;
    let empty = scope.directories.is_empty();
    if empty {
        return Ok(None);
    }
    let root = crate::shared::fs_with_context::canonicalize(root)?;
    let no_exclusions = globs(&[])?;
    let files: BTreeSet<_> = file_discovery::maintained_files(&root, &no_exclusions)?
        .into_iter()
        .collect();
    let settings = rule
        .architecture
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("architecture rule without settings"))?;
    let parsed = analysis::Parsed::new(&root, &files, &scope)?;
    let (resolvers, issues) = analysis::Resolvers::new(&root, &files, parsed.rust(), settings)?;
    let analyzed = dependencies(&resolvers, &parsed.scope())?;
    let declarations = parsed.rust().iter();
    let sources = declarations.filter(|(_, references)| references.declares_only);
    let declaring = contract_rules::Declaring {
        root: &root,
        files: &files,
        sources: sources.map(|(path, _)| path.as_path()).collect(),
    };
    let open = declaring.open_directories()?;
    Ok(Some(Measured {
        root,
        scope,
        settings,
        issues,
        analyzed,
        open,
    }))
}

// DECISION: D225
#[derive(Default)]
pub struct Checked {
    pub findings: Vec<Diagnostic>,
    pub edges: Edges,
}

pub fn run(root: &Path, rule: &Rule, inventory: &Inventory) -> Result<Checked> {
    let Some(Measured {
        root,
        scope,
        settings,
        mut issues,
        analyzed,
        open,
    }) = measure(root, rule, inventory)?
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
    // DECISION: D121
    issues.extend(contract_rules::fan_out(&analyzed.edges, settings));
    // DECISION: D079
    issues.extend(contracts.check_coupling(&analyzed.edges));
    let findings = issues
        .into_iter()
        .map(|issue| diagnostic(rule, issue))
        .collect::<Result<_>>()?;
    let edges = Edges::new(analyzed.edges, open);
    Ok(Checked { findings, edges })
}

struct Analysis {
    edges: Vec<Dependency>,
    issues: Vec<Issue>,
    used: Option<analysis::Externals>,
}
fn dependencies(
    resolvers: &analysis::Resolvers<'_>,
    sources: &BTreeMap<&PathBuf, &References>,
) -> Result<Analysis> {
    let mut edges = Vec::new();
    let mut issues = Vec::new();
    let mut used = analysis::Externals::default();
    let mut complete = true;
    for dependencies in resolvers.dependencies(sources)?.into_values() {
        let analysis::Dependencies {
            edges: resolved,
            incomplete,
            violations,
            used: references_used,
        } = dependencies;
        edges.extend(resolved);
        complete &= incomplete.is_empty();
        issues.extend(incomplete);
        issues.extend(violations);
        used.rust.extend(references_used.rust);
        used.python.extend(references_used.python);
    }
    Ok(Analysis {
        edges,
        issues,
        used: complete.then_some(used),
    })
}

// DECISION: D076
// DECISION: D141
fn unused_externals(
    settings: &Settings,
    scope: &Scope,
    used: Option<&analysis::Externals>,
) -> Vec<Issue> {
    let Some(used) = used else {
        return Vec::new();
    };
    let searched = format!(
        "{count} files this rule reads under {root}",
        count = scope.files.len(),
        root = common_root(&scope.directories).display()
    );
    let rust = settings
        .external
        .rust
        .iter()
        .filter(|name| !RUST_SEED.contains(&name.as_str()) && !used.rust.contains(*name))
        .map(|name| format!("Rust dependency {name}"));
    let python = settings
        .external
        .python
        .iter()
        .filter(|name| !PYTHON_SEED.contains(&name.as_str()) && !used.python.contains(*name))
        .map(|name| format!("Python dependency {name}"));
    unused(Path::new("."), &searched, rust.chain(python))
}

fn unused(owner: &Path, searched: &str, dependencies: impl Iterator<Item = String>) -> Vec<Issue> {
    dependencies
        .map(|dependency| Issue {
            path: owner.into(),
            line: None,
            message: format!(
                "declared external {dependency} is not named in the {searched}; \
                 add the file that uses it to this rule's selection, or remove the declaration"
            ),
        })
        .collect()
}

fn common_root(directories: &BTreeSet<PathBuf>) -> PathBuf {
    let mut paths = directories.iter();
    let first = paths.next().cloned().unwrap_or_default();
    let common = paths.fold(first, |common, path| {
        let shared = common
            .ancestors()
            .find(|ancestor| path.starts_with(ancestor));
        shared.map(Path::to_path_buf).unwrap_or_default()
    });
    let top = common.as_os_str().is_empty();
    if top { PathBuf::from(".") } else { common }
}
