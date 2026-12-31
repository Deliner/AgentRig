use crate::settings_model::project_model::Command;
use crate::structural_lint::architecture::{CargoModules, Unread, cargo_modules, package_around};
use crate::structural_lint::languages::rust_tests;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) const EVERYTHING: &str = "::";
const CRATES_APART: [&str; 3] = ["benches", "examples", "tests"];

struct Test {
    name: String,
    paths: Vec<String>,
}

impl Test {
    fn selected_by(&self, target: &str) -> bool {
        let case_of = target
            .rsplit_once("::")
            .filter(|(_, case)| !case.is_empty());
        self.paths.iter().any(|path| {
            path.contains(target) || case_of.is_some_and(|(test, _)| path.ends_with(test))
        })
    }

    fn selected_by_any(&self, targets: &[&String]) -> bool {
        targets.iter().any(|target| self.selected_by(target))
    }
}

pub(super) struct Selection<'a> {
    pub expected: Option<Vec<&'a String>>,
    pub actual: Vec<&'a String>,
}

struct Remainder<'t>(&'t str);

impl<'t> Remainder<'t> {
    fn head(&self) -> &'t str {
        self.0.split("::").next().unwrap_or_default()
    }

    fn declared_in(&self, text: &str) -> bool {
        let head = self.head();
        let module = self.0.contains("::");
        names(text).any(|found| {
            if module {
                found == head
            } else {
                found.starts_with(head)
            }
        })
    }
}

pub(super) struct CargoTests<'a> {
    root: &'a Path,
    files: &'a [PathBuf],
    modules: BTreeMap<PathBuf, Vec<Vec<String>>>,
    tests: BTreeMap<PathBuf, Vec<Test>>,
    packages: BTreeSet<PathBuf>,
    gaps: Vec<Unread>,
}

// DECISION: D304
impl<'a> CargoTests<'a> {
    pub fn collect(root: &'a Path, files: &'a [PathBuf], command: &Command) -> Result<Self> {
        let CargoModules {
            files: modules,
            packages,
            gaps,
        } = cargo_modules(root, files, &command.argv, &command.cwd)?;
        let mut tests = BTreeMap::new();
        for (path, bases) in modules.iter().filter(|(path, _)| rust_source(path)) {
            let source = fs::read_to_string(root.join(path))?;
            let found: Vec<Test> = rust_tests(path, &source)?
                .into_iter()
                .map(|name| Test {
                    paths: bases
                        .iter()
                        .map(|module| suffix(module, 0) + &name)
                        .collect(),
                    name,
                })
                .collect();
            tests.insert(path.clone(), found);
        }
        Ok(Self {
            root,
            files,
            modules,
            tests,
            packages,
            gaps,
        })
    }

    pub fn unplaced(&self, path: &Path) -> Result<Option<&str>> {
        let placed = self.modules.contains_key(path) || self.is_in_a_crate_apart(path);
        let gap = (!placed).then(|| self.gap_before(path)).flatten();
        let Some(Unread { place, .. }) = gap else {
            return Ok(None);
        };
        let source = fs::read_text(self.root.join(path))?;
        let tests = source.map(|source| rust_tests(path, &source)).transpose()?;
        let tested = tests.is_some_and(|tests| !tests.is_empty());
        Ok(tested.then_some(place))
    }

    fn is_in_a_crate_apart(&self, path: &Path) -> bool {
        package_around(self.root, path).is_some_and(|package| {
            let mut apart = CRATES_APART.iter().map(|folder| package.join(folder));
            apart.any(|folder| path.starts_with(folder))
        })
    }

    fn gap_before(&self, path: &Path) -> Option<&Unread> {
        let package = package_around(self.root, path);
        let untested = package.filter(|package| !self.packages.contains(*package));
        let mut gaps = self.gaps.iter();
        match untested {
            Some(_) => gaps.find(|gap| package_around(self.root, &gap.file) == untested),
            None => gaps.next(),
        }
    }

    pub fn unselected(&self, path: &Path, targets: &[&String]) -> Vec<&str> {
        let tests = self.tests.get(path).into_iter().flatten();
        tests
            .filter(|test| !test.selected_by_any(targets))
            .map(|test| test.name.as_str())
            .collect()
    }

    pub fn unshared(&self, selection: &Selection<'_>) -> Vec<&str> {
        let expected = |test: &&Test| {
            let targets = selection.expected.as_ref();
            targets.is_none_or(|targets| test.selected_by_any(targets))
        };
        let tests: Vec<&Test> = self.tests.values().flatten().filter(expected).collect();
        let shared = tests
            .iter()
            .any(|test| test.selected_by_any(&selection.actual));
        if shared {
            return Vec::new();
        }
        tests.into_iter().map(|test| test.name.as_str()).collect()
    }

    pub fn named_by(&self, target: &str) -> Result<bool> {
        let unresolved = self.modules.is_empty();
        let everything = target == EVERYTHING;
        let known = unresolved || everything || self.places(target);
        if known {
            return Ok(true);
        }
        let qualified = target.contains("::");
        if qualified {
            return Ok(self.continues_a_module(target)? || self.names_an_unreached_file(target)?);
        }
        for path in self.files.iter().filter(|path| rust_source(path)) {
            let text = fs::read_text(self.root.join(path))?.unwrap_or_default();
            let named = names(&text).any(|name| name.contains(target));
            if named {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn places(&self, target: &str) -> bool {
        let mut modules = self.modules.values().flatten();
        let mut tests = self.tests.values().flatten();
        modules.any(|module| suffix(module, 0).contains(target))
            || tests.any(|test| test.selected_by(target))
    }

    fn continues_a_module(&self, target: &str) -> Result<bool> {
        for (path, bases) in &self.modules {
            let modules = bases.iter();
            let rests: Vec<Remainder<'_>> = modules
                .flat_map(|module| self.remainders(module, target))
                .collect();
            let foreign = rests.is_empty();
            if foreign {
                continue;
            }
            let text = fs::read_to_string(self.root.join(path))?;
            let declared = rests.iter().any(|rest| rest.declared_in(&text));
            if declared {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn remainders<'t>(&self, module: &[String], target: &'t str) -> Vec<Remainder<'t>> {
        let crate_root = module.is_empty().then_some(target);
        (0..module.len())
            .filter_map(|start| target.strip_prefix(suffix(module, start).as_str()))
            .chain(crate_root)
            .map(Remainder)
            .filter(|rest| {
                let child = rest.head();
                let mut modules = self.modules.values().flatten();
                let own_file = modules.any(|other| {
                    other
                        .split_last()
                        .is_some_and(|(name, parent)| name == child && parent == module)
                });
                !own_file
            })
            .collect()
    }

    fn names_an_unreached_file(&self, target: &str) -> Result<bool> {
        let files = self.files.iter();
        for path in files.filter(|path| rust_source(path) && !self.modules.contains_key(*path)) {
            let source = fs::read_text(self.root.join(path))?.unwrap_or_default();
            let text = format!("{}\n{source}", path.display());
            let mut segments = target.split("::").filter(|segment| !segment.is_empty());
            let named = segments.all(|segment| names(&text).any(|name| name.starts_with(segment)));
            if named {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

pub(super) fn rust_source(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
}

fn suffix(module: &[String], start: usize) -> String {
    let parts = module.iter().skip(start);
    parts.map(|part| format!("{part}::")).collect()
}

fn names(text: &str) -> impl Iterator<Item = &str> {
    text.split(|character: char| !character.is_alphanumeric() && character != '_')
}
