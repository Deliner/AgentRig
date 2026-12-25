use super::resolver::Rust;
use super::use_aliases::Located;
use crate::structural_lint::architecture::extraction::RustImport;
use anyhow::Result;
use std::{collections::BTreeSet, path::Path, slice::from_ref};

const ENTRIES: [&str; 2] = ["mod.rs", "lib.rs"];

pub struct Unopened<'a> {
    pub file: &'a Path,
    pub line: usize,
    pub name: &'a str,
    pub entry: &'a Path,
}

type Openings = BTreeSet<Vec<String>>;

impl Rust<'_> {
    pub fn unopened(&self) -> Vec<Unopened<'_>> {
        let entries = self.files.iter().filter(|(file, _)| entry(file));
        entries
            .flat_map(|(file, module)| match self.opened(module) {
                Ok(opened) => self.beside(file, &opened),
                Err(_) => Vec::new(),
            })
            .collect()
    }

    fn beside<'s>(&'s self, entry_file: &'s Path, opened: &Openings) -> Vec<Unopened<'s>> {
        let mut unopened = Vec::new();
        let neighbours = self
            .files
            .iter()
            .filter(|(file, _)| file.parent() == entry_file.parent() && !entry(file));
        for (file, module) in neighbours {
            for item in &self.sources[file].rust_items {
                let own = item.scope.is_empty();
                let key = [module.as_slice(), from_ref(&item.name)].concat();
                let hidden = own && !opened.contains(&key);
                let line = item.offered.filter(|_| hidden);
                unopened.extend(line.map(|line| Unopened {
                    file,
                    line,
                    name: &item.name,
                    entry: entry_file,
                }));
            }
        }
        unopened
    }

    fn opened(&self, entry: &[String]) -> Result<Openings> {
        let mut opened = Openings::new();
        let mut seen = BTreeSet::new();
        let mut pending = vec![entry.to_vec()];
        while let Some(module) = pending.pop() {
            let known = !seen.insert(module.clone());
            if known {
                continue;
            }
            for import in self.public_imports(&module) {
                let glob = import.name == "*";
                let located = match glob {
                    true => self.container(&import.path, &module)?,
                    false => self.definition(&import.path, &module)?,
                };
                match located {
                    Located::Module(target) if glob => {
                        opened.extend(self.items_of(&target));
                        pending.push(target);
                    }
                    Located::Item(item) if !glob => {
                        let named = item.name.map(|name| [item.module, vec![name]].concat());
                        opened.extend(named);
                    }
                    Located::Module(_) | Located::Item(_) | Located::External(_) => {}
                }
            }
        }
        Ok(opened)
    }

    fn public_imports(&self, module: &[String]) -> Vec<&RustImport> {
        let file = &self.modules[module].file;
        let inside = module.trim_prefix(self.files[file].as_slice());
        let imports = self.sources[file].rust_imports.iter();
        imports
            .filter(|import| import.visibility.public() && import.scope == inside)
            .collect()
    }

    fn items_of(&self, module: &[String]) -> Vec<Vec<String>> {
        let directly = self
            .items
            .iter()
            .filter(|item| item.split_last().is_some_and(|(_, owner)| owner == module));
        directly.cloned().collect()
    }
}

fn entry(file: &Path) -> bool {
    ENTRIES.iter().any(|name| file.ends_with(name))
}
