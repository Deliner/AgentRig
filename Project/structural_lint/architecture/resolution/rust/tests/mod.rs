mod aliases;
mod compiled;
mod expansion;
mod external;
mod module_tree;

use crate::structural_lint::architecture::extraction::{
    self, PathEnd, References, Target, WrittenIn,
};
use crate::structural_lint::architecture::resolution::resolved::{
    Chosen, Outside, Reading, Resolved,
};
use crate::structural_lint::architecture::resolution::rust::Rust;
use anyhow::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    path::{Path, PathBuf},
};

fn sources(files: &[(&str, &str)]) -> BTreeMap<PathBuf, References> {
    files
        .iter()
        .map(|(path, text)| {
            (
                PathBuf::from(path),
                extraction::extract(Path::new(path), text, &BTreeSet::new()).unwrap(),
            )
        })
        .collect()
}

fn path(value: &str) -> Target {
    Target::RustPath {
        path: value.into(),
        end: PathEnd::Name,
        scope: Vec::new(),
        brought: Vec::new(),
        written_in: WrittenIn::Module,
    }
}

fn led(resolver: &Rust<'_>, source: &str, target: &Target) -> Result<Resolved> {
    let source = Path::new(source);
    let asked = resolver.asked(source, target)?;
    let elsewhere = asked.is_empty();
    if elsewhere {
        return resolver.resolve(source, target);
    }
    let mut combined = Resolved::default();
    for mut asked in asked {
        let readings = mem::take(&mut asked.readings);
        let Chosen { taken, guessed } = Chosen::among(readings, Outside::presumed);
        for Reading { path, .. } in taken.iter().chain(&guessed) {
            combined.extend(resolver.read(&asked, path)?);
        }
    }
    Ok(combined)
}

fn expected(file: &str) -> BTreeSet<PathBuf> {
    BTreeSet::from([file.into()])
}
