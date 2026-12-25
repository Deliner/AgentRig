use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::Repository;
use anyhow::Result;
use std::{
    collections::BTreeSet,
    ffi::OsString,
    path::{Path, PathBuf},
};

pub(super) fn maintained_directories(
    repository: &Repository<'_>,
    root: &Path,
    files: &[String],
) -> Result<Vec<PathBuf>> {
    let known: BTreeSet<_> = files
        .iter()
        .flat_map(|file| Path::new(file).ancestors().skip(1))
        .collect();
    let mut output = Vec::new();
    let mut round = vec![PathBuf::new()];
    while !round.is_empty() {
        let Walked {
            directories,
            unknown,
        } = walk(root, round, &known)?;
        output.extend(directories);
        round = repository.unignored(unknown)?;
    }
    output.sort();
    Ok(output)
}

struct Walked {
    directories: Vec<PathBuf>,
    unknown: Vec<PathBuf>,
}

fn walk(root: &Path, start: Vec<PathBuf>, known: &BTreeSet<&Path>) -> Result<Walked> {
    let mut walked = Walked {
        directories: Vec::new(),
        unknown: Vec::new(),
    };
    let mut pending = start;
    while let Some(directory) = pending.pop() {
        for name in subdirectories(&root.join(&directory))? {
            let path = directory.join(name);
            let listed = known.contains(path.as_path());
            match listed {
                true => pending.push(path),
                false => walked.unknown.push(path),
            }
        }
        let nested = !directory.as_os_str().is_empty();
        if nested {
            walked.directories.push(directory);
        }
    }
    Ok(walked)
}

fn subdirectories(directory: &Path) -> Result<Vec<OsString>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let control = entry.file_name() == ".git";
        let skip = control || !kind.is_dir();
        if skip {
            continue;
        }
        found.push(entry.file_name());
    }
    Ok(found)
}
