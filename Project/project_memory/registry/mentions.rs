use super::catalog::{self, Catalog, Index};
use crate::structural_lint::source_parsers;
use crate::system_access::fs_with_context as fs;
use anyhow::{Result, ensure};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

pub struct Numbers {
    decisions: Index,
    invariants: Index,
}

impl Numbers {
    pub fn read(memory: &Path) -> Result<Self> {
        Ok(Self {
            decisions: catalog::index(memory, Catalog::Decisions)?,
            invariants: catalog::index(memory, Catalog::Invariants)?,
        })
    }

    fn catalogs(&self) -> [(Catalog, &Index); 2] {
        [
            (Catalog::Decisions, &self.decisions),
            (Catalog::Invariants, &self.invariants),
        ]
    }

    pub fn live(&self) -> BTreeSet<String> {
        let indexes = self.catalogs().into_iter();
        let rows = indexes.flat_map(|(_, index)| &index.rows);
        rows.map(|row| row.id.clone()).collect()
    }

    pub fn cancelled(&self, id: &str) -> bool {
        self.catalogs().into_iter().any(|(catalog, index)| {
            let issued = catalog
                .number(id)
                .is_some_and(|number| number > 0 && number < index.next);
            issued && !index.rows.iter().any(|row| row.id == id)
        })
    }
}

pub(super) fn mentioned(line: &str) -> impl Iterator<Item = &str> {
    line.split(|part: char| !part.is_ascii_alphanumeric() && part != '_')
        .filter(|word| {
            Catalog::ALL
                .into_iter()
                .any(|catalog| catalog.number(word).is_some())
        })
}

pub struct Searched<'a> {
    pub root: &'a Path,
    pub files: &'a [PathBuf],
    pub cards: &'a [PathBuf],
}

pub(super) fn refuse_cancelled(searched: &Searched<'_>, numbers: &Numbers) -> Result<()> {
    let mut found = Vec::new();
    let outside_cards = searched
        .files
        .iter()
        .filter(|file| !searched.cards.iter().any(|card| file.starts_with(card)));
    for file in outside_cards {
        let Ok(source) = String::from_utf8(fs::read(searched.root.join(file))?) else {
            continue;
        };
        let unnamed = mentioned(&source).all(|id| !numbers.cancelled(id));
        if unnamed {
            continue;
        }
        for (number, line) in checked_lines(file, &source)? {
            let cancelled = mentioned(line).filter(|id| numbers.cancelled(id));
            found.extend(cancelled.map(|id| format!("{id} at {}:{number}", file.display())));
        }
    }
    ensure!(
        found.is_empty(),
        "a cancelled number stays only in cards and test data; remove or rewrite the line: {}",
        found.join(", ")
    );
    Ok(())
}

fn checked_lines<'a>(file: &Path, source: &'a str) -> Result<Vec<(usize, &'a str)>> {
    let numbered = source.lines().enumerate();
    let numbered = numbered.map(|(index, line)| (index + 1, line));
    let data = file.components().any(|part| part.as_os_str() == "tests");
    let whole = !data;
    if whole {
        return Ok(numbered.collect());
    }
    let comments: BTreeSet<usize> = source_parsers::comments(file, source)?
        .into_iter()
        .map(|comment| comment.line)
        .collect();
    Ok(numbered
        .filter(|(number, _)| comments.contains(number))
        .collect())
}
