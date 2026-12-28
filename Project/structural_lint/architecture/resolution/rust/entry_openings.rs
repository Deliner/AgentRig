use super::{
    name_answer::Located,
    name_query::{Asker, Wanted},
    resolver::Rust,
};
use crate::structural_lint::architecture::extraction::{PathEnd, References, RustImport};
use anyhow::{Context as _, Result, ensure};
use std::{collections::BTreeSet, iter::once, path::Path, slice::from_ref};

const ENTRIES: [&str; 2] = ["mod.rs", "lib.rs"];
const KEYWORDS: [&str; 3] = ["crate", "self", "super"];

pub struct Unopened<'a> {
    pub file: &'a Path,
    pub line: usize,
    pub name: &'a str,
    pub entry: &'a Path,
}

type Openings = BTreeSet<Vec<String>>;

struct Part<'a> {
    source: &'a References,
    inside: &'a [String],
}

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
                if glob {
                    let target = self.module_at(&import.path, &module, &Openings::new())?;
                    opened.extend(target.iter().flat_map(|target| self.items_of(target)));
                    pending.extend(target);
                } else {
                    let named = self.named(&import.path, &module)?;
                    pending.extend(named.iter().filter(|key| self.inline(key)).cloned());
                    opened.extend(named);
                }
            }
            pending.extend(self.open_modules(&module));
        }
        Ok(opened)
    }

    fn named(&self, path: &str, scope: &[String]) -> Result<Openings> {
        let mut named = Openings::new();
        let mut pending: Vec<Vec<String>> = self
            .written(path, scope, &Openings::new())?
            .into_iter()
            .collect();
        while let Some(key) = pending.pop() {
            let known = !named.insert(key.clone());
            if known {
                continue;
            }
            let (name, module) = key.split_last().context("empty Rust name")?;
            for line in self.uses.wildcards(module) {
                let target = self.module_at(&line.import.path, module, &Openings::new())?;
                pending.extend(target.map(|target| [target, vec![name.clone()]].concat()));
            }
            if let Some(line) = self.uses.named(&key) {
                pending.extend(self.written(&line.import.path, module, &Openings::new())?);
            }
        }
        Ok(named)
    }

    fn written(
        &self,
        path: &str,
        scope: &[String],
        followed: &Openings,
    ) -> Result<Option<Vec<String>>> {
        let (module, name) = match path.rsplit_once("::") {
            None => (Some(scope.to_vec()), path),
            Some(("", name)) => (None, name),
            Some((prefix, name)) => (self.module_at(prefix, scope, followed)?, name),
        };
        Ok(module.map(|module| [module, vec![name.to_owned()]].concat()))
    }

    fn imported_module(&self, key: &[String], followed: &Openings) -> Result<Option<Vec<String>>> {
        let fresh = !followed.contains(key);
        let line = fresh.then(|| self.uses.named(key)).flatten();
        if let Some(line) = line {
            let followed = followed | &Openings::from([key.to_vec()]);
            let module = self.module_at(&line.import.path, &line.module, &followed)?;
            let found = module.is_some();
            if found {
                return Ok(module);
            }
        }
        let (name, owner) = key.split_last().context("empty Rust name")?;
        let wildcard = self.uses.wildcards(owner).next().is_some();
        let written = line.is_some_and(|line| line.conditions.is_empty());
        let made = !written && self.generated.contains(owner);
        let unseen = wildcard || made;
        ensure!(!unseen, "{name} may be a module that `*` or a macro brings");
        Ok(None)
    }

    fn module_at(
        &self,
        path: &str,
        scope: &[String],
        followed: &Openings,
    ) -> Result<Option<Vec<String>>> {
        let keyword = path
            .rsplit("::")
            .next()
            .is_some_and(|name| KEYWORDS.contains(&name));
        let end = PathEnd::Module;
        let wanted = Wanted { path, end };
        match self.located(wanted, scope, Asker::OtherCrate)? {
            Located::Module(module) if keyword => return Ok(Some(module)),
            Located::External(origin) if origin == path.trim_start_matches("::") => {
                return Ok(None);
            }
            Located::Module(_) | Located::Item(_) | Located::External(_) => {}
        }
        let Some(key) = self.written(path, scope, followed)? else {
            return Ok(None);
        };
        let declared = self.modules.contains_key(&key);
        if declared {
            return Ok(Some(key));
        }
        let itself = self.names_itself(&key) || self.names_itself(&[path.to_owned()]);
        if itself {
            return Ok(Some(Vec::new()));
        }
        let (name, owner) = key.split_last().context("empty Rust name")?;
        let declares_type = self.declares_type(name, owner);
        match declares_type {
            true => Ok(None),
            false => self.imported_module(&key, followed),
        }
    }

    fn declares_type(&self, name: &str, module: &[String]) -> bool {
        self.parts(module).iter().any(|part| {
            let mut items = part.source.rust_items.iter();
            items.any(|item| {
                item.namespace.holds_types() && item.name == name && item.scope == part.inside
            })
        })
    }

    fn public_imports<'s>(&'s self, module: &'s [String]) -> Vec<&'s RustImport> {
        let parts = self.parts(module).into_iter();
        parts
            .flat_map(|part| {
                let imports = part.source.rust_imports.iter();
                imports.filter(move |import| import.access.public() && import.scope == part.inside)
            })
            .collect()
    }

    fn open_modules(&self, module: &[String]) -> Vec<Vec<String>> {
        let inside = |key: &[String]| key.split_last().is_some_and(|(_, owner)| owner == module);
        let open = self
            .modules
            .iter()
            .filter(|(_, module)| module.access.public());
        let open = open.map(|(key, _)| key);
        open.filter(|key| inside(key) && self.inline(key))
            .cloned()
            .collect()
    }

    fn inline(&self, key: &[String]) -> bool {
        let owner = key
            .split_last()
            .and_then(|(_, owner)| self.modules.get(owner));
        let around = owner.zip(self.modules.get(key));
        around.is_some_and(|(owner, module)| owner.file == module.file)
    }

    fn parts<'s>(&'s self, module: &'s [String]) -> Vec<Part<'s>> {
        let files = once(&self.modules[module].file).chain(self.included.keys());
        files
            .flat_map(|file| {
                let source = &self.sources[file];
                let bases = self.bases(file).into_iter();
                bases
                    .filter_map(|base| module.strip_prefix(base.as_slice()))
                    .map(move |inside| Part { source, inside })
            })
            .collect()
    }

    fn items_of(&self, module: &[String]) -> Vec<Vec<String>> {
        let directly = self
            .items
            .keys()
            .filter(|item| item.split_last().is_some_and(|(_, owner)| owner == module));
        directly.cloned().collect()
    }
}

fn entry(file: &Path) -> bool {
    ENTRIES.iter().any(|name| file.ends_with(name))
}
