use super::dependencies::{Dependencies, Sources, incomplete};
use super::disallowed::{Named, Policy, Rules};
use crate::structural_lint::architecture::{
    contract_rules::{Dependency, Relation},
    extraction::{References, Target},
    python_resolution::{Python, Resolved},
};
use crate::structural_lint::rule_identities::Settings;
use crate::system_access::{fs_with_context as fs, parallel_map::in_parallel};
use anyhow::{Result, ensure};
use globset::GlobSet;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub(super) struct PythonSources<'a> {
    pub asked: Sources<'a>,
    pub python: Python<'a>,
    pub policy: &'a Policy<'a>,
    // DECISION: D146
    pub test_code: &'a GlobSet,
}

impl<'a> PythonSources<'a> {
    pub fn new(asked: Sources<'a>, settings: &'a Settings, rules: Rules<'a>) -> Result<Self> {
        let Rules { policy, test_code } = rules;
        let external = &settings.external.python;
        Ok(Self {
            asked,
            python: Python::new(&settings.python_root, asked.files, external)?,
            policy,
            test_code,
        })
    }

    pub fn dependencies(&self, read: &BTreeMap<PathBuf, References>) -> Result<Dependencies> {
        let files = Vec::from_iter(read);
        let measured = in_parallel(&files, |(path, references)| self.of(path, references))?;
        let mut all = Dependencies::default();
        for dependencies in measured {
            all.add(dependencies);
        }
        Ok(all)
    }

    fn of(&self, path: &Path, references: &References) -> Dependencies {
        let mut found = Dependencies::default();
        found.incomplete.extend(references.issues.iter().cloned());
        for reference in &references.items {
            let line = reference.line;
            let resolved = match self.resolve(path, &reference.target) {
                Ok(resolved) => resolved,
                Err(error) => {
                    found.incomplete.insert(incomplete(path, Some(line), error));
                    continue;
                }
            };
            for external in &resolved.external {
                let module = external.split('.').next().unwrap_or_default();
                found.used.python.insert(module.to_owned());
                // DECISION: D105
                let named = Named {
                    owner: Some(module),
                    path: external,
                };
                let banned = self.policy.check(path, line, named);
                found.violations.extend(banned);
            }
            found.edges.extend(self.edges(path, line, resolved));
        }
        found
    }

    fn resolve(&self, path: &Path, target: &Target) -> Result<Resolved> {
        let resolved = self.python.resolve(path, target)?;
        for file in resolved.files.iter().chain(&resolved.initializers) {
            let real = fs::canonicalize(self.asked.root.join(file))?;
            ensure!(
                real.starts_with(self.asked.root),
                "dependency target escapes project root: {}",
                file.display()
            );
        }
        Ok(resolved)
    }

    // DECISION: D146
    // DECISION: D227
    fn edges(&self, path: &Path, line: usize, resolved: Resolved) -> Vec<Dependency> {
        let test = self.test_code.is_match(path);
        let edge = |target, relation| Dependency {
            source: path.to_path_buf(),
            target,
            line,
            relation,
            test,
        };
        let files = resolved.files.into_iter();
        let files = files.map(|file| edge(file, Relation::Use));
        let initialized = resolved.initializers.into_iter();
        let initializers = initialized.map(|file| edge(file, Relation::Initialization));
        files.chain(initializers).collect()
    }
}
