use super::name_answer::Located;
use super::name_query::{Kind, Query, Skipped, Viewer, Wanted, key};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::{PathEnd, Target};
use std::collections::HashSet;

struct Written {
    path: String,
    end: PathEnd,
    module: Vec<String>,
}

impl Written {
    fn entered(self) -> Vec<Vec<String>> {
        let Self {
            path,
            end,
            mut module,
        } = self;
        let mut names = Vec::from_iter(path.split("::"));
        match end {
            PathEnd::Module | PathEnd::TypeFirst => {}
            PathEnd::Type | PathEnd::Name | PathEnd::Unwritten => drop(names.pop()),
        }
        let mut entered = Vec::new();
        for name in names {
            match name {
                "crate" => module.clear(),
                "self" => {}
                "super" => drop(module.pop()),
                _ => {
                    module.push(name.to_owned());
                    entered.push(module.clone());
                }
            }
        }
        entered
    }
}

impl Rust<'_> {
    pub(super) fn enters_an_import(&self, wanted: Wanted<'_>, scope: &[String]) -> bool {
        let entered = self.entered.get_or_init(|| self.entered_names());
        let lines = self.uses.lines.iter().filter(|line| line.module == scope);
        let mut named = lines.filter(|line| line.import.path == wanted.path);
        named.any(|line| entered.contains(&key(scope, &line.import.name)))
    }

    fn entered_names(&self) -> HashSet<Vec<String>> {
        let mut entered = HashSet::new();
        for file in self.files.keys().chain(self.included.keys()) {
            let bases = self.bases(file);
            for reference in &self.sources[file].items {
                let bases = bases.iter();
                let paths = bases.filter_map(|base| self.written_in(base, &reference.target));
                entered.extend(paths.flat_map(Written::entered));
            }
        }
        self.behind_wildcards(entered)
    }

    fn written_in(&self, base: &[String], target: &Target) -> Option<Written> {
        let Target::RustPath {
            path,
            end,
            scope,
            brought,
            ..
        } = target
        else {
            return None;
        };
        let module = [base, scope].concat();
        Some(Written {
            path: self.taken_path(path, brought, &module),
            end: *end,
            module,
        })
    }

    fn behind_wildcards(&self, mut entered: HashSet<Vec<String>>) -> HashSet<Vec<String>> {
        let mut pending = Vec::from_iter(entered.iter().cloned());
        while let Some(name) = pending.pop() {
            let declared = self.modules.contains_key(&name) || self.uses.named(&name).is_some();
            let behind = if declared {
                Vec::new()
            } else {
                self.behind_a_wildcard(&name)
            };
            for brought in behind {
                let new = entered.insert(brought.clone());
                pending.extend(new.then_some(brought));
            }
        }
        entered
    }

    fn behind_a_wildcard(&self, name: &[String]) -> Vec<Vec<String>> {
        let Some((last, module)) = name.split_last() else {
            return Vec::new();
        };
        let query = Query::settled(Viewer::Module(module.to_vec()));
        let brought = self.uses.wildcards(module).filter_map(|line| {
            let answer = line.answer(Kind::Container, Skipped::Nothing);
            let opened = match answer.place()? {
                Located::Module(opened) => opened,
                Located::Item(_) | Located::External(_) => return None,
            };
            let brought = key(&opened, last);
            let named = self.uses.named(&brought);
            let seen = named.is_none_or(|line| query.sees(&opened, line.import.access));
            seen.then_some(brought)
        });
        brought.collect()
    }
}
