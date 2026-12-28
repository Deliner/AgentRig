use super::scope::Scope;
use crate::settings_model::paths::globs;
use crate::structural_lint::architecture::{
    contract_rules::{Dependency, Issue, Relation, Rooted},
    extraction::{self, BareName, PathEnd, Reference, References, Target},
    resolution::{
        python::Python,
        resolved::Resolved,
        rust::{Rust, Unopened},
    },
};
use crate::structural_lint::rule_identities::{Settings, TEST_CODE};
use crate::system_access::fs_with_context as fs;
use crate::system_access::parallel_map::in_parallel;
use anyhow::{Result, ensure};
use globset::GlobSet;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub(super) struct Wanted {
    pub files: BTreeSet<PathBuf>,
    pub names: BTreeSet<String>,
}

fn extract(root: &Path, wanted: &Wanted) -> Result<BTreeMap<PathBuf, References>> {
    let files: Vec<&PathBuf> = wanted.files.iter().collect();
    let parsed = in_parallel(&files, |path| {
        read(Rooted { root, path }, &wanted.names).unwrap_or_else(|error| References {
            issues: vec![incomplete(path, None, error)],
            ..References::default()
        })
    })?;
    Ok(files.into_iter().cloned().zip(parsed).collect())
}

pub(super) struct Parsed<'s> {
    rust: BTreeMap<PathBuf, References>,
    others: BTreeMap<PathBuf, References>,
    scope: &'s BTreeSet<PathBuf>,
}

impl<'s> Parsed<'s> {
    pub fn new(
        root: &Path,
        files: &BTreeSet<PathBuf>,
        scope: &'s Scope,
        names: BTreeSet<String>,
    ) -> Result<Self> {
        let rust_files: BTreeSet<&PathBuf> = files
            .iter()
            .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
            .collect();
        let files: BTreeSet<PathBuf> = rust_files
            .iter()
            .copied()
            .chain(&scope.files)
            .cloned()
            .collect();
        let (rust, others) = extract(root, &Wanted { files, names })?
            .into_iter()
            .partition(|(path, _)| rust_files.contains(path));
        Ok(Self {
            rust,
            others,
            scope: &scope.files,
        })
    }

    pub fn rust(&self) -> &BTreeMap<PathBuf, References> {
        &self.rust
    }

    pub fn scope(&self) -> BTreeMap<&PathBuf, &References> {
        let rust = self
            .rust
            .iter()
            .filter(|(path, _)| self.scope.contains(*path));
        rust.chain(&self.others).collect()
    }
}

fn read(located: Rooted<'_>, names: &BTreeSet<String>) -> Result<References> {
    let file = fs::canonicalize(located.absolute())?;
    ensure!(
        file.starts_with(located.root),
        "source escapes project root"
    );
    extraction::extract(located.path, &fs::read_to_string(file)?, names)
}

fn incomplete(path: &Path, line: Option<usize>, error: anyhow::Error) -> Issue {
    Issue {
        path: path.into(),
        line,
        message: format!("dependency analysis incomplete: {error:#}"),
    }
}

#[derive(Default)]
pub(super) struct Externals {
    pub rust: BTreeSet<String>,
    pub python: BTreeSet<String>,
}

impl Externals {
    fn record(&mut self, target: &Target, external: &str) {
        let (set, first) = match target {
            Target::PythonModule(_) | Target::PythonFrom { .. } => {
                (&mut self.python, external.split('.').next())
            }
            Target::RustPath { .. }
            | Target::RustMacro(_)
            | Target::RustDerive { .. }
            | Target::RustModule { .. }
            | Target::RustInclude { .. } => (
                &mut self.rust,
                external.trim_start_matches("::").split("::").next(),
            ),
        };
        if let Some(name) = first.filter(|name| !name.is_empty()) {
            set.insert(name.to_owned());
        }
    }
}

pub(super) struct Resolvers<'a> {
    root: &'a Path,
    files: &'a BTreeSet<PathBuf>,
    python: Python<'a>,
    rust: Vec<Rust<'a>>,
    crates: &'a BTreeMap<String, PathBuf>,
    disallowed: super::disallowed::Policy<'a>,
    // DECISION: D146
    test_code: GlobSet,
}

impl<'a> Resolvers<'a> {
    pub fn new(
        root: &'a Path,
        files: &'a BTreeSet<PathBuf>,
        sources: &'a BTreeMap<PathBuf, References>,
        settings: &'a Settings,
    ) -> Result<(Self, Vec<Issue>)> {
        let mut rust = Vec::new();
        let mut issues = Vec::new();
        let roots = Vec::from_iter(&settings.rust_roots);
        let external = &settings.external.rust;
        let resolvers = in_parallel(&roots, |root| {
            Rust::new(root, sources, external, &settings.rust_crates)
        })?;
        for (path, resolver) in roots.into_iter().zip(resolvers) {
            match resolver {
                Ok(resolver) => rust.push(resolver),
                Err(error) => issues.push(incomplete(path, None, error)),
            }
        }
        Ok((
            Self {
                root,
                files,
                python: Python::new(&settings.python_root, files, &settings.external.python)?,
                rust,
                crates: &settings.rust_crates,
                disallowed: super::disallowed::Policy::new(&settings.disallowed)?,
                test_code: globs(&TEST_CODE.iter().map(|&p| p.into()).collect::<Vec<_>>())?,
            },
            issues,
        ))
    }

    pub fn unopened(&self) -> Result<Vec<Unopened<'_>>> {
        let resolvers = Vec::from_iter(&self.rust);
        let unopened = in_parallel(&resolvers, |resolver| resolver.unopened())?;
        Ok(unopened.into_iter().flatten().collect())
    }

    pub fn resolve(&self, path: &Path, target: &Target) -> Result<Resolved> {
        let resolved = match target {
            Target::RustMacro(_) => self.rust_macro(path, target),
            Target::PythonModule(_) | Target::PythonFrom { .. } => {
                self.python.resolve(path, target)
            }
            Target::RustPath { .. }
            | Target::RustDerive { .. }
            | Target::RustModule { .. }
            | Target::RustInclude { .. } => self.rust(path, target),
        }?;
        for file in resolved.files.iter().chain(&resolved.initializers) {
            ensure!(
                fs::canonicalize(self.root.join(file))?.starts_with(self.root),
                "dependency target escapes project root: {}",
                file.display()
            );
        }
        Ok(resolved)
    }

    fn rust_macro(&self, path: &Path, target: &Target) -> Result<Resolved> {
        let resolved = self.rust(path, target)?;
        for file in &resolved.files {
            ensure!(
                self.files.contains(file),
                "embedded resource is absent from source inventory: {}",
                file.display()
            );
        }
        Ok(resolved)
    }

    fn rust(&self, path: &Path, target: &Target) -> Result<Resolved> {
        let owners: Vec<_> = self
            .rust
            .iter()
            .filter(|resolver| resolver.contains_source(path))
            .collect();
        ensure!(
            !owners.is_empty(),
            "source has no successfully analyzed Rust crate root"
        );
        let mut combined = Resolved::default();
        for resolver in owners {
            let resolved = resolver.resolve(path, target)?;
            for origin in &resolved.external {
                let files = self.linked(origin, target.end())?;
                combined.files.extend(files);
            }
            combined.files.extend(resolved.files);
            combined.external.extend(resolved.external);
        }
        Ok(combined)
    }

    fn linked(&self, origin: &str, end: PathEnd) -> Result<BTreeSet<PathBuf>> {
        let mut files = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut pending = vec![origin.to_owned()];
        while let Some(reference) = pending.pop() {
            let reference = reference.trim_start_matches("::");
            let (name, suffix) = reference.split_once("::").unwrap_or((reference, ""));
            let Some(root) = self.crates.get(name) else {
                continue;
            };
            let entering = visited.is_empty();
            ensure!(
                visited.insert(reference.to_owned()),
                "cyclic local Rust crate reference: {reference}"
            );
            let resolver = self
                .rust
                .iter()
                .find(|resolver| resolver.is_root(root))
                .ok_or_else(|| {
                    anyhow::anyhow!("local Rust crate root was not analyzed: {}", root.display())
                })?;
            let path = match suffix.is_empty() {
                true => "crate".into(),
                false => format!("crate::{suffix}"),
            };
            let next = resolver.exported(&path, end)?;
            if entering {
                let elsewhere = !next.external.is_empty();
                files.extend(next.files);
                files.extend(elsewhere.then(|| root.clone()));
            }
            pending.extend(next.external);
        }
        Ok(files)
    }

    pub fn dependencies(
        &self,
        sources: &BTreeMap<&PathBuf, &References>,
    ) -> Result<BTreeMap<PathBuf, Dependencies>> {
        let files: Vec<_> = sources.iter().collect();
        let resolved = in_parallel(&files, |(path, references)| self.resolved(path, references))?;
        let paths = files.into_iter().map(|(path, _)| (*path).clone());
        Ok(paths.zip(resolved).collect())
    }

    fn resolved(&self, path: &Path, references: &References) -> Dependencies {
        let mut gaps = BTreeSet::from_iter(references.issues.iter().cloned());
        let mut violations = BTreeSet::new();
        let mut edges = Vec::new();
        let mut used = Externals::default();
        for reference in &references.items {
            match self.resolve(path, &reference.target) {
                Ok(resolved) => {
                    for external in &resolved.external {
                        used.record(&reference.target, external);
                        // DECISION: D105
                        violations.extend(self.disallowed.check(path, reference.line, external));
                    }
                    edges.extend(self.edges(path, reference, resolved));
                }
                Err(error) => {
                    gaps.insert(incomplete(path, Some(reference.line), error));
                }
            }
        }
        violations.extend(self.disallowed.methods(path, &references.propagated_calls));
        let bare = references.bare_names.iter();
        violations.extend(bare.flat_map(|bare| self.behind_a_wildcard(path, bare)));
        Dependencies {
            edges,
            incomplete: gaps,
            violations,
            used,
        }
    }

    // DECISION: D105
    fn behind_a_wildcard(&self, path: &Path, bare: &BareName) -> Vec<Issue> {
        let owners = self.rust.iter();
        owners
            .map(|resolver| resolver.outside_names(path, bare))
            .flat_map(|names| self.banned(path, bare.line, &names))
            .collect()
    }

    // DECISION: D105
    fn banned(&self, path: &Path, line: usize, names: &[String]) -> Vec<Issue> {
        for name in names {
            let opened = self.opened_by_a_crate(name);
            let given = opened.is_some();
            let origins = opened.unwrap_or_else(|| BTreeSet::from([name.clone()]));
            let banned = origins.iter().filter(|name| self.disallowed.names(name));
            let banned = banned.filter_map(|name| self.disallowed.check(path, line, name));
            let banned = Vec::from_iter(banned);
            let settled = given || !banned.is_empty();
            if settled {
                return banned;
            }
        }
        Vec::new()
    }

    // DECISION: D105
    fn opened_by_a_crate(&self, name: &str) -> Option<BTreeSet<String>> {
        let (owner, rest) = name.trim_start_matches("::").split_once("::")?;
        let root = self.crates.get(owner)?;
        let resolver = self.rust.iter().find(|resolver| resolver.is_root(root))?;
        resolver.opens(&format!("crate::{rest}"))
    }

    // DECISION: D136
    // DECISION: D146
    // DECISION: D227
    fn edges(&self, path: &Path, reference: &Reference, resolved: Resolved) -> Vec<Dependency> {
        let test = reference.test || self.test_code.is_match(path);
        let edge = |target, relation| Dependency {
            source: path.to_path_buf(),
            target,
            line: reference.line,
            relation,
            test,
        };
        let relation = reference.target.relation();
        let files = resolved.files.into_iter().map(|file| edge(file, relation));
        let initialized = resolved.initializers.into_iter();
        let initializers = initialized.map(|file| edge(file, Relation::Initialization));
        files.chain(initializers).collect()
    }
}

// DECISION: D141
pub(super) struct Dependencies {
    pub edges: Vec<Dependency>,
    pub incomplete: BTreeSet<Issue>,
    pub violations: BTreeSet<Issue>,
    pub used: Externals,
}
