use super::name_query::{Wanted, key};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::{PathEnd, Target};
use std::collections::HashSet;

struct Written<'p> {
    path: &'p str,
    end: PathEnd,
    module: Vec<String>,
}

impl<'p> Written<'p> {
    fn of(target: &'p Target, base: &[String]) -> Option<Self> {
        let Target::RustPath {
            path, end, scope, ..
        } = target
        else {
            return None;
        };
        Some(Self {
            path,
            end: *end,
            module: [base, scope].concat(),
        })
    }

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
                let paths = bases.filter_map(|base| Written::of(&reference.target, base));
                entered.extend(paths.flat_map(Written::entered));
            }
        }
        entered
    }
}
