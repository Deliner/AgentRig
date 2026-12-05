use super::dependency::Dependency;
use super::graph::Couplings;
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
    // DECISION: D259
    pub fn check_coupling(&self, edges: &[Dependency]) -> Vec<Issue> {
        let couplings = super::graph::couplings(edges);
        let declarations = self.declarations.iter();
        declarations
            .filter_map(|(directory, declaration)| {
                let budget = declaration.dependents();
                overused(Budgeted { directory, budget }, &couplings)
            })
            .collect()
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

struct Budgeted<'a> {
    directory: &'a Path,
    budget: usize,
}

// DECISION: D259
fn overused(budgeted: Budgeted<'_>, couplings: &Couplings<'_>) -> Option<Issue> {
    let Budgeted { directory, budget } = budgeted;
    let uses = couplings.uses.get(directory)?;
    let users = couplings.users.get(directory)?;
    let within = users.len() <= budget;
    if within {
        return None;
    }
    Some(Issue {
        path: directory.join(CONTRACT_FILENAME),
        line: None,
        message: format!(
            "directory is depended on by {count} other directories (budget {budget}): {users}; it depends on {uses}; reduce incoming coupling, or remove every dependency of its own, since a directory that depends on no other project directory has no limit",
            count = users.len(),
            users = named(users),
            uses = named(uses)
        ),
    })
}

fn named(directories: &BTreeMap<&Path, &Dependency>) -> String {
    let named = directories.iter().map(|(directory, edge)| {
        let directory = super::graph::directory_key(directory);
        format!(
            "{directory} ({evidence})",
            directory = directory.display(),
            evidence = super::graph::evidence(edge)
        )
    });
    named.collect::<Vec<_>>().join(", ")
}
