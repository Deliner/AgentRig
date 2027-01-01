use super::dependencies::{Sources, incomplete};
use crate::structural_lint::architecture::{
    contract_rules::Rooted,
    extraction::{self, References, RustSource},
};
use crate::system_access::{fs_with_context as fs, parallel_map::in_parallel};
use anyhow::{Result, ensure};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct RustTexts {
    pub texts: BTreeMap<PathBuf, String>,
    pub sources: BTreeMap<PathBuf, RustSource>,
}

struct Read {
    text: String,
    source: RustSource,
}

impl RustTexts {
    pub fn of(asked: Sources<'_>) -> Result<Self> {
        let files = asked.files.iter().filter(|path| is_rust(path));
        let files = Vec::from_iter(files);
        let read = in_parallel(&files, |path| {
            let root = asked.root;
            read_rust(Rooted { root, path }).unwrap_or_else(|error| Read {
                text: String::new(),
                source: RustSource {
                    malformed: Some(incomplete(path, None, error)),
                    ..RustSource::default()
                },
            })
        })?;
        let mut all = Self::default();
        for (path, Read { text, source }) in files.into_iter().zip(read) {
            all.texts.insert(path.clone(), text);
            all.sources.insert(path.clone(), source);
        }
        Ok(all)
    }
}

fn read_rust(file: Rooted<'_>) -> Result<Read> {
    let text = read(file)?;
    let source = RustSource::read(file.path, &text)?;
    Ok(Read { text, source })
}

pub(super) fn python_references(asked: Sources<'_>) -> Result<BTreeMap<PathBuf, References>> {
    let files = asked.scope.iter().filter(|path| !is_rust(path));
    let files = Vec::from_iter(files);
    let read = in_parallel(&files, |path| {
        let root = asked.root;
        let text = read(Rooted { root, path });
        let references = text.and_then(|text| extraction::extract(path, &text));
        references.unwrap_or_else(|error| References {
            issues: vec![incomplete(path, None, error)],
            ..References::default()
        })
    })?;
    Ok(files.into_iter().cloned().zip(read).collect())
}

fn is_rust(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
}

fn read(source: Rooted<'_>) -> Result<String> {
    let file = fs::canonicalize(source.absolute())?;
    ensure!(file.starts_with(source.root), "source escapes project root");
    Ok(fs::read_to_string(file)?)
}
