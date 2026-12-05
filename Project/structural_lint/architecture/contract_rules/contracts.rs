use super::dependency::Dependency;
use super::issue::Issue;
use super::policy::{Declaration, Rooted};
use crate::structural_lint::rule_identities::CONTRACT_FILENAME;
use crate::structural_lint::targeting::file_discovery::Inventory;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub struct Contracts {
    declarations: BTreeMap<PathBuf, Declaration>,
}

impl Contracts {
    pub fn check_inventory(&self, root: &Path, inventory: &Inventory) -> Vec<Issue> {
        let mut issues = Vec::new();
        for (path, declaration) in &self.declarations {
            let rooted = Rooted { root, path };
            issues.extend(super::inventory::check(rooted, declaration, inventory));
        }
        issues
    }

    // DECISION: D257
    pub fn check_descriptions(&self) -> Vec<Issue> {
        let declarations = self.declarations.iter();
        declarations
            .flat_map(|(directory, declaration)| self.differing(directory, declaration))
            .collect()
    }

    fn differing(&self, directory: &Path, declaration: &Declaration) -> Vec<Issue> {
        let parent = directory.join(CONTRACT_FILENAME);
        let lines = declaration.directories().iter();
        let differing = lines.filter_map(|(name, line)| {
            let child = directory.join(name);
            let child = child.trim_prefix(".");
            let described = self.declarations.get(child)?;
            (described.purpose() != line).then(|| child.join(CONTRACT_FILENAME))
        });
        differing
            .map(|child| Issue {
                path: parent.clone(),
                line: None,
                message: format!(
                    "directories line differs from the purpose in {child}; write the same text in {parent} and {child}",
                    child = child.display(),
                    parent = parent.display()
                ),
            })
            .collect()
    }

    // DECISION: D079
    // DECISION: D142
    pub fn check_coupling(&self, edges: &[Dependency]) -> Vec<Issue> {
        let dependents = super::graph::dependents(edges);
        let mut issues = Vec::new();
        for (directory, declaration) in &self.declarations {
            let budget = declaration.dependents();
            let Some(sources) = dependents.get(directory.as_path()) else {
                continue;
            };
            let over_budget = sources.len() > budget;
            if over_budget {
                let named: Vec<_> = sources
                    .iter()
                    .map(|(source, edge)| {
                        let source = super::graph::directory_key(source);
                        format!(
                            "{source} ({evidence})",
                            source = source.display(),
                            evidence = super::graph::evidence(edge)
                        )
                    })
                    .collect();
                issues.push(Issue {
                    path: directory.join(CONTRACT_FILENAME),
                    line: None,
                    message: format!(
                        "directory is depended on by {count} other directories (budget {budget}): {listed}; reduce incoming coupling or raise the declared dependents budget",
                        count = sources.len(),
                        listed = named.join(", ")
                    ),
                });
            }
        }
        issues
    }

    // DECISION: D228
    pub fn groups(&self) -> BTreeSet<PathBuf> {
        let declarations = self.declarations.iter();
        let groups = declarations.filter(|(_, declaration)| declaration.group());
        groups.map(|(directory, _)| directory.clone()).collect()
    }

    pub fn load(root: &Path, directories: &BTreeSet<PathBuf>) -> Loaded {
        let mut contracts = Self {
            declarations: BTreeMap::new(),
        };
        let mut issues = Vec::new();
        for path in directories {
            let directory = path;
            match (Rooted { root, path }).declaration() {
                Ok(declaration) => {
                    contracts
                        .declarations
                        .insert(directory.clone(), declaration);
                }
                Err(error) => issues.push(Issue {
                    path: directory.join(CONTRACT_FILENAME),
                    line: None,
                    message: format!("invalid or missing directory contract: {error:#}"),
                }),
            }
        }
        Loaded { contracts, issues }
    }
}

pub struct Loaded {
    pub contracts: Contracts,
    pub issues: Vec<Issue>,
}
