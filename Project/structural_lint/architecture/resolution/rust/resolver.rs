use super::name_query::{Kind, Wanted};
use super::use_lines::{Placed, UseLines};
use crate::structural_lint::architecture::extraction::{
    Access, MacroBody, Made, PathEnd, References, RustImport, RustItem, Target, WrittenIn,
};
use crate::structural_lint::architecture::resolution::resolved::{Reading, Resolved};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub(super) struct Module {
    pub(super) file: PathBuf,
    pub(super) directory: PathBuf,
    pub(super) access: Access,
    pub(super) conditions: Vec<String>,
}

// DECISION: D136
pub struct Asked {
    pub readings: Vec<Reading>,
    pub kinds: &'static [Kind],
    pub length: usize,
    pub scope: Vec<String>,
    pub end: PathEnd,
    pub written_in: WrittenIn,
}

pub struct Rust<'a> {
    pub(super) sources: &'a BTreeMap<PathBuf, References>,
    pub(super) external: BTreeSet<String>,
    pub(super) local: BTreeMap<String, PathBuf>,
    pub(super) own: BTreeSet<String>,
    pub(super) modules: HashMap<Vec<String>, Module>,
    pub(super) files: BTreeMap<PathBuf, Vec<String>>,
    pub(super) items: HashMap<Vec<String>, Vec<Placed<&'a RustItem>>>,
    pub(super) variants: HashMap<Vec<String>, Vec<&'a str>>,
    pub(super) crates: HashMap<Vec<String>, Vec<Placed<&'a RustImport>>>,
    pub(super) uses: UseLines<'a>,
    pub(super) taken: HashMap<String, usize>,
    pub(super) entered: OnceLock<HashSet<Vec<String>>>,
    // DECISION: D136
    pub(super) included: BTreeMap<PathBuf, BTreeSet<Vec<String>>>,
    pub(super) generated: HashSet<Vec<String>>,
    // DECISION: D105
    pub(super) made: HashMap<Vec<String>, Vec<Made>>,
    pub(super) bodies: HashMap<&'a str, Vec<&'a MacroBody>>,
    pub(super) macros: BTreeMap<Vec<String>, PathBuf>,
}

impl<'a> Rust<'a> {
    pub fn is_root(&self, path: &Path) -> bool {
        self.files.get(path).is_some_and(Vec::is_empty)
    }

    pub fn contains_source(&self, path: &Path) -> bool {
        self.files.contains_key(path) || self.included.contains_key(path)
    }

    pub fn new(
        root: &Path,
        sources: &'a BTreeMap<PathBuf, References>,
        external: &BTreeSet<String>,
        local: &BTreeMap<String, PathBuf>,
    ) -> Result<Self> {
        ensure!(
            sources.contains_key(root),
            "crate root is missing from source inventory: {}",
            root.display()
        );
        let mut resolver = Self::empty(sources);
        resolver.external = external.iter().chain(local.keys()).cloned().collect();
        resolver.local = local.clone();
        let own = local.iter().filter(|(_, file)| *file == root);
        resolver.own = own.map(|(name, _)| name.clone()).collect();
        resolver.load_tree(root)?;
        Ok(resolver)
    }

    pub(super) fn empty(sources: &'a BTreeMap<PathBuf, References>) -> Self {
        Self {
            sources,
            external: BTreeSet::new(),
            local: BTreeMap::new(),
            own: BTreeSet::new(),
            modules: HashMap::new(),
            files: BTreeMap::new(),
            items: HashMap::new(),
            variants: HashMap::new(),
            crates: HashMap::new(),
            uses: UseLines::default(),
            taken: HashMap::new(),
            entered: OnceLock::new(),
            included: BTreeMap::new(),
            generated: HashSet::new(),
            made: HashMap::new(),
            bodies: HashMap::new(),
            macros: BTreeMap::new(),
        }
    }

    pub(super) fn bases(&self, source: &Path) -> Vec<&Vec<String>> {
        self.files
            .get(source)
            .into_iter()
            .chain(self.included.get(source).into_iter().flatten())
            .collect()
    }

    // DECISION: D136
    pub fn asked(&self, source: &Path, target: &Target) -> Result<Vec<Asked>> {
        let bases = self.known_bases(source)?.into_iter();
        let asked = bases.filter_map(|base| self.asked_in(base, target));
        Ok(asked.collect())
    }

    fn known_bases(&self, source: &Path) -> Result<Vec<&Vec<String>>> {
        let bases = self.bases(source);
        ensure!(
            !bases.is_empty(),
            "source is not in the declared crate module tree"
        );
        Ok(bases)
    }

    fn asked_in(&self, base: &[String], target: &Target) -> Option<Asked> {
        let Target::RustPath {
            path,
            end,
            scope,
            brought,
            written_in,
        } = target
        else {
            return None;
        };
        let scope = [base, scope].concat();
        let wanted = Wanted { path, end: *end };
        let readings = match written_in {
            WrittenIn::UseLine => self.readings_of_a_line(wanted, brought, &scope),
            WrittenIn::Module | WrittenIn::MacroRule => {
                self.readings_past_crates(wanted, brought, &scope)
            }
        };
        Some(Asked {
            readings,
            kinds: wanted.kinds(),
            length: path.split("::").count(),
            scope,
            end: *end,
            written_in: *written_in,
        })
    }

    // DECISION: D136
    pub fn read(&self, asked: &Asked, path: &str) -> Result<Resolved> {
        let end = asked.end;
        self.path_result(Wanted { path, end }, &asked.scope, asked.written_in)
    }

    // DECISION: D136
    pub fn resolve(&self, source: &Path, target: &Target) -> Result<Resolved> {
        let mut combined = Resolved::default();
        for base in self.known_bases(source)? {
            combined.extend(self.resolve_in(source, base, target)?);
        }
        Ok(combined)
    }

    fn resolve_in(&self, source: &Path, base: &[String], target: &Target) -> Result<Resolved> {
        match target {
            Target::RustMacro(call) => self.macro_result(source, base, call),
            Target::RustDerive { path, scope } => self.derive_result(path, &[base, scope].concat()),
            Target::RustModule { path, .. } => {
                let key = [base, path].concat();
                let module = self
                    .modules
                    .get(&key)
                    .context("module declaration was not resolved")?;
                Ok(Resolved {
                    files: BTreeSet::from([module.file.clone()]),
                    ..Resolved::default()
                })
            }
            Target::RustInclude { file, .. } => self.include_result(source, file),
            Target::RustPath { .. } | Target::PythonModule(_) | Target::PythonFrom { .. } => {
                bail!("not a reference to a Rust module, macro or included file")
            }
        }
    }
}
