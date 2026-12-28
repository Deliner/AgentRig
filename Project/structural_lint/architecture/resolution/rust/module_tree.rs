use super::name_query::key;
use super::resolver::{Module, Rust};
use super::use_lines::Placed;
use crate::structural_lint::architecture::extraction::{
    Access, Generated, Reference, References, Target,
};
use crate::structural_lint::architecture::resolution::resolved::Resolved;
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
};

impl<'a> Rust<'a> {
    // DECISION: D144
    pub fn modules(
        root: &Path,
        sources: &'a BTreeMap<PathBuf, References>,
    ) -> BTreeMap<PathBuf, Vec<Vec<String>>> {
        let mut tree = Self::empty(sources);
        let planted = sources.contains_key(root) && tree.plant(root).is_ok();
        let mut pending: Vec<_> = planted.then(|| Pending::root(root)).into_iter().collect();
        while let Some(next) = pending.pop() {
            for reference in &sources[&next.file].items {
                // DECISION: D144 silent-error
                let declared = tree.declare(&next.base, reference).ok().flatten();
                // DECISION: D144 silent-error
                let included = tree
                    .include(&next.file, &next.base, reference)
                    .ok()
                    .flatten();
                pending.extend(declared);
                pending.extend(included);
            }
        }
        let files = tree.files.keys().chain(tree.included.keys());
        files
            .map(|file| {
                (
                    file.clone(),
                    tree.bases(file).into_iter().cloned().collect(),
                )
            })
            .collect()
    }
}

// DECISION: D136
struct Pending {
    file: PathBuf,
    base: Vec<String>,
    conditions: Vec<String>,
}

impl Pending {
    fn root(root: &Path) -> Self {
        Self {
            file: root.to_path_buf(),
            base: Vec::new(),
            conditions: Vec::new(),
        }
    }

    fn under(self, conditions: &[String]) -> Self {
        let conditions = [conditions, &self.conditions].concat();
        Self { conditions, ..self }
    }

    fn placed<T>(&self, written: T, conditions: &[String]) -> Placed<T> {
        let conditional = !(self.conditions.is_empty() && conditions.is_empty());
        Placed {
            written,
            conditional,
        }
    }
}

impl Rust<'_> {
    // DECISION: D136
    pub(super) fn load_tree(&mut self, root: &Path) -> Result<()> {
        self.plant(root)?;
        let mut pending = vec![Pending::root(root)];
        while let Some(next) = pending.pop() {
            pending.extend(self.load(&next)?);
        }
        self.taken = self.taken_names();
        self.follow_uses();
        self.validate_expansions()
    }

    fn plant(&mut self, root: &Path) -> Result<()> {
        self.modules.insert(
            Vec::new(),
            Module {
                file: root.into(),
                directory: root.parent().context("crate root has no parent")?.into(),
                access: Access::Public,
                conditions: Vec::new(),
            },
        );
        self.files.insert(root.into(), Vec::new());
        Ok(())
    }

    fn load(&mut self, next: &Pending) -> Result<Vec<Pending>> {
        let Pending { file, base, .. } = next;
        let sources = self.sources;
        let source = sources
            .get(file)
            .context("declared module source is missing")?;
        if let Some(issue) = source.issues.first() {
            bail!(
                "{}:{}: {}",
                file.display(),
                issue.line.unwrap_or(1),
                issue.message
            );
        }
        let mut pending = Vec::new();
        for reference in &source.items {
            pending.extend(self.declare(base, reference)?);
            self.condition(next, reference);
            let included = self.include(file, base, reference)?;
            pending.extend(included.map(|inner| inner.under(&next.conditions)));
        }
        for item in &source.rust_items {
            let key = key(&[base.as_slice(), &item.scope].concat(), &item.name);
            let item = next.placed(item, &item.conditions);
            self.items.entry(key).or_default().push(item);
        }
        for variant in &source.rust_variants {
            let key = key(&[base.as_slice(), &variant.scope].concat(), &variant.name);
            self.variants.entry(key).or_default().push(&variant.owner);
        }
        self.expansions(file, base);
        for import in &source.rust_imports {
            let module = [base.as_slice(), &import.scope].concat();
            self.uses
                .add(module, next.placed(import, &import.conditions))
                .with_context(|| file.display().to_string())?;
        }
        self.name_crates(next);
        Ok(pending)
    }

    fn name_crates(&mut self, next: &Pending) {
        for named in &self.sources[&next.file].rust_crates {
            let known = named.path == "self" || self.external.contains(&named.path);
            if known {
                let scope = [next.base.as_slice(), &named.scope].concat();
                let placed = next.placed(named, &named.conditions);
                let lines = self.crates.entry(key(&scope, &named.name));
                lines.or_default().push(placed);
            }
        }
    }

    // DECISION: D136
    fn expansions(&mut self, file: &Path, base: &[String]) {
        let source = &self.sources[file];
        for item in &source.rust_macros {
            let mut key = [base, &item.scope].concat();
            key.push(item.name.clone());
            self.macros.insert(key, file.into());
        }
        for Generated { scope, names } in &source.rust_generated {
            let module = [base, scope].concat();
            self.made
                .extend(names.iter().map(|name| key(&module, name)));
            self.generated.insert(module);
        }
    }

    // DECISION: D136
    fn include(
        &mut self,
        file: &Path,
        base: &[String],
        reference: &Reference,
    ) -> Result<Option<Pending>> {
        let Target::RustInclude {
            file: included,
            scope,
            conditions,
        } = &reference.target
        else {
            return Ok(None);
        };
        let file = included_file(file, included)?;
        let base = [base, scope].concat();
        let fresh = self.sources.contains_key(&file)
            && self
                .included
                .entry(file.clone())
                .or_default()
                .insert(base.clone());
        Ok(fresh.then_some(Pending {
            file,
            base,
            conditions: conditions.clone(),
        }))
    }

    pub(super) fn include_result(&self, source: &Path, file: &str) -> Result<Resolved> {
        let target = included_file(source, file)?;
        ensure!(
            self.sources.contains_key(&target),
            "included Rust source is absent from source inventory: {}",
            target.display()
        );
        Ok(Resolved {
            files: BTreeSet::from([target]),
            initializers: BTreeSet::new(),
            external: BTreeSet::new(),
        })
    }

    fn condition(&mut self, within: &Pending, reference: &Reference) {
        let Target::RustModule { path, .. } = &reference.target else {
            return;
        };
        let declared = self.modules.get_mut(&[&within.base[..], path].concat());
        if let Some(module) = declared {
            module.conditions.extend_from_slice(&within.conditions);
        }
    }

    fn declare(&mut self, base: &[String], reference: &Reference) -> Result<Option<Pending>> {
        let Target::RustModule { path, inline, .. } = &reference.target else {
            return Ok(None);
        };
        let (_, parent) = path.split_last().context("empty Rust module declaration")?;
        let key = [base, path].concat();
        let parent = self
            .modules
            .get(&[base, parent].concat())
            .context("parent module is unresolved")?;
        let mut module = self.module_location(parent, reference)?;
        let pending = (!inline).then(|| Pending {
            file: module.file.clone(),
            base: key.clone(),
            conditions: Vec::new(),
        });
        let written = pending.iter().map(|next| &self.sources[&next.file]);
        let within = written.flat_map(|source| source.rust_conditions.iter().cloned());
        module.conditions.extend(within);
        let duplicate = self.modules.insert(key.clone(), module).is_some();
        ensure!(!duplicate, "duplicate Rust module {}", key.join("::"));
        if let Some(next) = &pending {
            ensure!(
                !self.files.contains_key(&next.file),
                "Rust source is declared by multiple modules: {}",
                next.file.display()
            );
            self.files.insert(next.file.clone(), key);
        }
        Ok(pending)
    }

    fn module_location(&self, parent: &Module, reference: &Reference) -> Result<Module> {
        let Target::RustModule {
            path,
            inline,
            access,
            conditions,
            file,
        } = &reference.target
        else {
            bail!("expected Rust module declaration");
        };
        if let Some(value) = file {
            let file = self.explicit_file(parent, value)?;
            let directory = file.parent().context("module source parent required")?;
            return Ok(Module {
                directory: directory.into(),
                file,
                access: *access,
                conditions: conditions.clone(),
            });
        }
        let name = path.last().context("empty Rust module declaration")?;
        let directory = parent.directory.join(name);
        let file = match inline {
            true => parent.file.clone(),
            false => self.module_file(&directory).with_context(|| {
                format!(
                    "{file}:{line}: module {name}",
                    file = parent.file.display(),
                    line = reference.line
                )
            })?,
        };
        Ok(Module {
            file,
            directory,
            access: *access,
            conditions: conditions.clone(),
        })
    }

    fn explicit_file(&self, parent: &Module, value: &str) -> Result<PathBuf> {
        let file = normalize(
            &parent
                .file
                .parent()
                .context("module source parent required")?
                .join(value),
        )?;
        ensure!(
            self.sources.contains_key(&file),
            "explicit Rust module source is missing: {}",
            file.display()
        );
        Ok(file)
    }

    fn module_file(&self, directory: &Path) -> Result<PathBuf> {
        let candidates: Vec<_> = [directory.with_extension("rs"), directory.join("mod.rs")]
            .into_iter()
            .filter(|file| self.sources.contains_key(file))
            .collect();
        ensure!(
            candidates.len() == 1,
            "expected exactly one module source (name.rs or name/mod.rs), found {}",
            candidates.len()
        );
        Ok(candidates[0].clone())
    }
}

fn included_file(source: &Path, file: &str) -> Result<PathBuf> {
    let parent = source.parent().context("included source has no parent")?;
    normalize(&parent.join(file))
}

pub(super) fn normalize(path: &Path) -> Result<PathBuf> {
    let mut normalized = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::Normal(name) => normalized.push(name),
            Component::ParentDir => ensure!(normalized.pop(), "module path escapes project root"),
            Component::Prefix(_) | Component::RootDir => {
                bail!("module path must stay project-relative")
            }
        }
    }
    Ok(normalized)
}
