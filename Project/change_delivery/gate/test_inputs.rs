use super::cargo_tests::rust_source;
use crate::structural_lint::languages::{Base, WrittenPath, written_paths};
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MANIFEST: &str = "Cargo.toml";

pub(super) struct TestInput {
    pub source: PathBuf,
    pub file: PathBuf,
}

// DECISION: D297
pub(super) fn test_inputs(
    root: &Path,
    files: &[PathBuf],
    included: &BTreeSet<&PathBuf>,
) -> Result<Vec<TestInput>> {
    let known: BTreeSet<&Path> = files.iter().map(PathBuf::as_path).collect();
    let real = fs::canonicalize(root)?;
    let mut inputs = Vec::new();
    for source in included.iter().filter(|path| rust_source(path)) {
        let Ok(code) = String::from_utf8(fs::read(root.join(source))?) else {
            continue;
        };
        let written = written_paths(source, &code)?;
        let mut found = BTreeSet::new();
        'paths: for path in written
            .iter()
            .filter_map(|path| resolved(source, path, &known))
        {
            let Ok(file) = fs::canonicalize(real.join(path)) else {
                continue 'paths;
            };
            let own = file.strip_prefix(&real).ok().and_then(|own| known.get(own));
            found.extend(own.map(|own| own.to_path_buf()));
        }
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
    Some(base.join(&path.text)).filter(|path| !path.has_root())
}
