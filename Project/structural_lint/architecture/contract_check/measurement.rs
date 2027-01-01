use super::dependencies::{self, Dependencies, Externals};
use super::disallowed::{Policy, Rules};
use super::python_dependencies::PythonSources;
use super::read_sources::{RustTexts, python_references};
use super::rust_dependencies::RustProject;
use super::scope::Scope;
use super::visibility::visibility_issues;
use crate::settings_model::paths::globs;
use crate::structural_lint::architecture::contract_rules::{self, Dependency, Issue};
use crate::structural_lint::rule_identities::{Settings, TEST_CODE};
use crate::structural_lint::{rule_set::lint_config::Rule, targeting::inventory::Inventory};
use anyhow::Result;
use std::{
    collections::BTreeSet,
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
    pub(super) analyzed: Analysis,
    pub(super) open: BTreeSet<PathBuf>,
    pub(super) visibility: Vec<Issue>,
}

pub(super) fn measure<'r>(sources: Sources<'_>, rule: &'r Rule) -> Result<Option<Measured<'r>>> {
    let files = sources.files;
    let scope = Scope::new(rule, sources.inventory)?;
    let empty = scope.directories.is_empty();
    if empty {
        return Ok(None);
    }
    let root = crate::system_access::fs_with_context::canonicalize(sources.root)?;
    let settings = rule
        .architecture
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("architecture rule without settings"))?;
    let asked = dependencies::Sources {
        root: &root,
        files,
        scope: &scope.files,
    };
    let read = RustTexts::of(asked)?;
    let found = Found::of(asked, &read, settings)?;
    let declaring = read.sources.iter();
    let declaring = declaring.filter(|(_, source)| source.declares_only);
    let declaring = contract_rules::Declaring {
        root: &root,
        files,
        sources: declaring.map(|(path, _)| path.as_path()).collect(),
    };
    let open = declaring.open_directories()?;
    Ok(Some(Measured {
        root,
        scope,
        settings,
        analyzed: Analysis::of(found.dependencies),
        open,
        visibility: found.visibility,
    }))
}

struct Found {
    dependencies: Dependencies,
    visibility: Vec<Issue>,
}

impl Found {
    fn of(asked: dependencies::Sources<'_>, read: &RustTexts, settings: &Settings) -> Result<Self> {
        let policy = Policy::new(&settings.disallowed)?;
        let test_code = globs(&Vec::from_iter(
            TEST_CODE.iter().map(|&path| path.to_owned()),
        ))?;
        let rules = Rules {
            policy: &policy,
            test_code: &test_code,
        };
        let python = PythonSources::new(asked, settings, rules)?;
        let mut dependencies = python.dependencies(&python_references(asked)?)?;
        let rust = RustProject {
            asked,
            read,
            settings,
            rules,
        };
        let visibility = rust.measure(|meaning, found| {
            dependencies.add(found);
            visibility_issues(&meaning.unopened, read)
        })?;
        Ok(Self {
            dependencies,
            visibility,
        })
    }
}

pub(super) struct Analysis {
    pub(super) edges: Vec<Dependency>,
    pub(super) issues: Vec<Issue>,
    pub(super) used: Option<Externals>,
}

impl Analysis {
    // DECISION: D141
    fn of(found: Dependencies) -> Self {
        let complete = found.incomplete.is_empty();
        let issues = found.incomplete.into_iter().chain(found.violations);
        Self {
            edges: found.edges,
            issues: issues.collect(),
            used: complete.then_some(found.used),
        }
    }
}
