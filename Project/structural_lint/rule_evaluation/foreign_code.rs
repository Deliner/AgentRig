use crate::structural_lint::architecture::{Python, Target};
use crate::structural_lint::rule_identities::Settings;
use crate::structural_lint::source_reading::{Imported, Project, PythonImport, Source};
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// DECISION: D229
pub(super) struct Declared<'a> {
    settings: Vec<&'a Settings>,
    root: &'a Path,
    python: Vec<Python<'a>>,
}
impl<'a> Declared<'a> {
    pub(super) fn new(
        root: &'a Path,
        settings: Vec<&'a Settings>,
        files: &'a BTreeSet<PathBuf>,
    ) -> Result<Self> {
        let python = settings
            .iter()
            .map(|settings| Python::new(&settings.python_root, files, &settings.external.python))
            .collect::<Result<_>>()?;
        Ok(Self {
            settings,
            root,
            python,
        })
    }
    fn imported(&self, python: &Python<'_>, from: &Path, target: &Target) -> Imported {
        let Ok(resolved) = python.resolve(from, target) else {
            return Imported::Unknown;
        };
        let outside = !resolved.external.is_empty();
        if outside {
            return Imported::Outside;
        }
        let read: Result<Vec<Source>> = resolved
            .files
            .into_iter()
            .map(|path| {
                let text = fs::read_to_string(self.root.join(&path))?;
                Ok(Source { path, text })
            })
            .collect();
        match read {
            Ok(sources) => Imported::Inside(sources),
            Err(_) => Imported::Unknown,
        }
    }
}
impl Project for Declared<'_> {
    fn foreign_crate(&self, name: &str) -> bool {
        self.settings
            .iter()
            .any(|settings| settings.external.rust.contains(name))
    }
    fn python_import(&self, from: &Path, import: PythonImport<'_>) -> Imported {
        let target = Target::PythonFrom {
            module: import.module.to_owned(),
            names: vec![import.name.to_owned()],
        };
        let mut inside = None;
        for python in &self.python {
            match self.imported(python, from, &target) {
                Imported::Outside => return Imported::Outside,
                Imported::Inside(sources) => inside = inside.or(Some(sources)),
                Imported::Unknown => {}
            }
        }
        inside.map_or(Imported::Unknown, Imported::Inside)
    }
}
