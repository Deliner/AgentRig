use super::name_answer::Located;
use super::name_query::{Kind, Query, Skipped, Viewer, Wanted, key};
use super::resolver::Rust;
use super::use_lines::UseLine;
use crate::structural_lint::architecture::extraction::{Brought, PathEnd, RustMacro, Target};
use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
};

struct Written {
    module: Vec<String>,
    path: String,
    end: PathEnd,
    line: Option<String>,
}

impl Written {
    fn owners(&self) -> impl Iterator<Item = &str> {
        let whole = enters(self.end).then_some(self.path.as_str());
        let inner = self.path.match_indices("::");
        let inner = inner.filter_map(|(end, _)| self.path.get(..end));
        inner.chain(whole)
    }
}

fn enters(end: PathEnd) -> bool {
    match end {
        PathEnd::Module | PathEnd::TypeFirst => true,
        PathEnd::Type | PathEnd::Name | PathEnd::Unwritten => false,
    }
}

impl Rust<'_> {
    pub fn asked_end(&self, source: &Path, target: &Target) -> PathEnd {
        let entered = match target {
            Target::RustPath {
                path,
                end: end @ PathEnd::Unwritten,
                scope,
                brought,
                ..
            } => {
                let wanted = Wanted { path, end: *end };
                let mut bases = self.bases(source).into_iter();
                bases.any(|base| {
                    let scope = [base, scope.as_slice()].concat();
                    let taken = self.taken_paths(wanted, brought, &scope);
                    let mut taken = taken.iter();
                    taken.any(|path| self.enters_an_import(path, &scope))
                })
            }
            Target::RustPath { .. }
            | Target::RustMacro(_)
            | Target::RustDerive { .. }
            | Target::RustModule { .. }
            | Target::RustInclude { .. }
            | Target::PythonModule(_)
            | Target::PythonFrom { .. } => false,
        };
        match entered {
            true => PathEnd::TypeFirst,
            false => target.end(),
        }
    }

    pub(super) fn enters_an_import(&self, path: &str, scope: &[String]) -> bool {
        let entered = self.entered.get_or_init(|| self.entered_imports());
        entered.contains(&key(scope, path))
    }

    fn entered_imports(&self) -> HashSet<Vec<String>> {
        let lines = self.uses.lines.iter().filter(|line| self.doubtful(line));
        let names = BTreeSet::from_iter(lines.map(|line| line.import.name.as_str()));
        let mut pending = self.written_paths();
        let in_blocks = pending.iter().filter_map(|written| {
            let line = written.line.as_ref()?;
            Some(key(&written.module, line))
        });
        let mut entered = HashSet::from_iter(in_blocks);
        while let Some(written) = pending.pop() {
            for line in self.passed(&written, &names) {
                let new = entered.insert(key(&line.module, &line.import.path));
                pending.extend(new.then(|| Written {
                    module: line.module.clone(),
                    path: line.import.path.clone(),
                    end: PathEnd::Module,
                    line: None,
                }));
            }
        }
        entered
    }

    fn doubtful(&self, line: &UseLine<'_>) -> bool {
        let place = line.answer(Kind::Container, Skipped::Nothing).place();
        let elsewhere = place.is_some_and(|place| match place {
            Located::External(origin) => {
                let owner = origin.split("::").next().unwrap_or(&origin);
                self.local.contains_key(owner)
            }
            Located::Module(_) | Located::Item(_) => false,
        });
        elsewhere || line.brings.twofold()
    }

    fn written_paths(&self) -> Vec<Written> {
        let files = self.files.keys().chain(self.included.keys());
        let written = files.flat_map(|file| {
            let bases = self.bases(file).into_iter();
            bases.flat_map(|base| {
                let references = self.sources[file].items.iter();
                references.flat_map(|reference| self.paths_of(base, &reference.target))
            })
        });
        written.collect()
    }

    fn paths_of(&self, base: &[String], target: &Target) -> Vec<Written> {
        let taken = |path: &str, brought: &[Brought], scope: &[String], end| {
            let module = [base, scope].concat();
            let wanted = Wanted { path, end };
            let paths = self.taken_paths(wanted, brought, &module).into_iter();
            let written = paths.map(|path| {
                let mut lines = brought.iter().filter(|line| line.path() == path);
                let line = lines.find(|line| enters(end) || !line.rest.is_empty());
                Written {
                    module: module.clone(),
                    line: line.map(|line| line.named.clone()),
                    path,
                    end,
                }
            });
            written.collect()
        };
        match target {
            Target::RustPath {
                path,
                end,
                scope,
                brought,
                ..
            } => taken(path, brought, scope, *end),
            Target::RustMacro(RustMacro {
                path,
                scope,
                brought,
                ..
            }) => taken(path, brought, scope, PathEnd::Name),
            Target::RustDerive { path, scope } => taken(path, &[], scope, PathEnd::Name),
            Target::RustModule { .. }
            | Target::RustInclude { .. }
            | Target::PythonModule(_)
            | Target::PythonFrom { .. } => Vec::new(),
        }
    }

    fn passed(&self, written: &Written, names: &BTreeSet<&str>) -> Vec<&UseLine<'_>> {
        let named = |path: &&str| {
            path.rsplit("::")
                .next()
                .is_some_and(|name| names.contains(name))
        };
        let owners = written.owners().filter(named);
        let lines = owners.filter_map(|path| self.passed_line(path, &written.module));
        lines.collect()
    }

    fn passed_line(&self, path: &str, module: &[String]) -> Option<&UseLine<'_>> {
        let query = Query::settled(Viewer::Module(module.to_vec()));
        let name = path.rsplit("::").next()?;
        let answer = self.meanings(module, path, &query).container.answer;
        let facades = answer.known_as()?.facades;
        facades.iter().find_map(|facade| {
            let line = self.uses.named(&key(facade, name))?;
            let seen = query.sees(facade, line.import.access);
            seen.then_some(line)
        })
    }
}
