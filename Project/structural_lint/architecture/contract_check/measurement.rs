use super::analysis;
use super::disallowed::Policy;
use super::scope::Scope;
use super::visibility::visibility_issues;
use crate::structural_lint::architecture::contract_rules::{self, Dependency, Issue};
use crate::structural_lint::architecture::extraction::References;
use crate::structural_lint::rule_identities::Settings;
use crate::structural_lint::{rule_set::lint_config::Rule, targeting::inventory::Inventory};
use anyhow::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub root: &'a Path,
    pub files: &'a BTreeSet<PathBuf>,
    pub inventory: &'a Inventory,
}

pub(super) struct Measured<'r> {
    pub(super) root: PathBuf,
    pub(super) scope: Scope,
    pub(super) settings: &'r Settings,
    pub(super) issues: Vec<Issue>,
    pub(super) analyzed: Analysis,
    pub(super) open: BTreeSet<PathBuf>,
    pub(super) visibility: Vec<Issue>,
}

pub(super) fn measure<'r>(sources: Sources<'_>, rule: &'r Rule) -> Result<Option<Measured<'r>>> {
    let Sources {
        root,
        files,
        inventory,
    } = sources;
    let scope = Scope::new(rule, inventory)?;
    let empty = scope.directories.is_empty();
    if empty {
        return Ok(None);
    }
    let root = crate::system_access::fs_with_context::canonicalize(root)?;
    let settings = rule
        .architecture
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("architecture rule without settings"))?;
    let banned = Policy::last_names(&settings.disallowed);
    let parsed = analysis::Parsed::new(&root, files, &scope, banned)?;
    let (resolvers, issues) = analysis::Resolvers::new(&root, files, parsed.rust(), settings)?;
    let analyzed = dependencies(&resolvers, &parsed.scope())?;
    let declarations = parsed.rust().iter();
    let sources = declarations.filter(|(_, references)| references.declares_only);
    let declaring = contract_rules::Declaring {
        root: &root,
        files,
        sources: sources.map(|(path, _)| path.as_path()).collect(),
    };
    let open = declaring.open_directories()?;
    let visibility = visibility_issues(&resolvers, parsed.rust())?;
    Ok(Some(Measured {
        root,
        scope,
        settings,
        issues,
        analyzed,
        open,
        visibility,
    }))
}

pub(super) struct Analysis {
    pub(super) edges: Vec<Dependency>,
    pub(super) issues: Vec<Issue>,
    pub(super) used: Option<analysis::Externals>,
}

pub(super) fn dependencies(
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
