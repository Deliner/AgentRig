use super::cargo_tests::rust_source;
use crate::structural_lint::languages::{Base, WrittenPath, written_paths};
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

const MANIFEST: &str = "Cargo.toml";

pub struct TestInput {
    pub source: PathBuf,
    pub file: PathBuf,
}

// DECISION: D297
pub fn test_inputs(
    root: &Path,
    files: &[PathBuf],
    included: &BTreeSet<&PathBuf>,
) -> Result<Vec<TestInput>> {
    let known: BTreeSet<&Path> = files.iter().map(PathBuf::as_path).collect();
    let mut inputs = Vec::new();
    for source in included.iter().filter(|path| rust_source(path)) {
        let Ok(code) = String::from_utf8(fs::read(root.join(source))?) else {
            continue;
        };
        let written = written_paths(source, &code)?;
        let found: BTreeSet<PathBuf> = written
            .iter()
            .filter_map(|path| resolved(source, path, &known))
            .filter(|file| known.contains(file.as_path()))
            .collect();
        inputs.extend(found.into_iter().map(|file| TestInput {
            source: source.to_path_buf(),
            file,
        }));
    }
    Ok(inputs)
}

fn resolved(source: &Path, path: &WrittenPath, known: &BTreeSet<&Path>) -> Option<PathBuf> {
    let base = match path.base {
        Base::Source => source.parent()?,
        Base::Package => source
            .ancestors()
            .skip(1)
            .find(|directory| known.contains(directory.join(MANIFEST).as_path()))?,
    };
    inside(&base.join(&path.text))
}

fn inside(path: &Path) -> Option<PathBuf> {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => result.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                let left = result.pop();
                left.then_some(())?;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(result)
}
