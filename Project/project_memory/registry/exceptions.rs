use super::catalog::{self, Catalog, exception_links};
use super::record::{self, Record};
use crate::project_memory::documents::target;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use crate::system_access::parallel_map::in_parallel;
use anyhow::{Result, ensure};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    decision: String,
    rule: String,
    file: PathBuf,
}

pub(super) fn check(context: &Context, memory: &Path, files: &[PathBuf]) -> Result<()> {
    let listed = listed(context, memory)?;
    let carried = carried(context, files)?;
    let root = crate::system_access::fs_with_context::resolve(&context.root)?;
    let describe = |entry: &Entry| {
        let Entry {
            decision,
            rule,
            file,
        } = entry;
        let file = file.trim_prefix(&root).display();
        format!("{decision} {rule} in {file}")
    };
    let unlisted: Vec<String> = carried.difference(&listed).map(describe).collect();
    ensure!(
        unlisted.is_empty(),
        "an exception counts only when its decision lists it under «Исключения» as [exception RULE](FILE); list it there or remove the exception: {}",
        unlisted.join(", ")
    );
    let absent: Vec<String> = listed.difference(&carried).map(describe).collect();
    ensure!(
        absent.is_empty(),
        "a decision lists an exception that its file does not carry; remove the entry or restore the exception: {}",
        absent.join(", ")
    );
    Ok(())
}
fn listed(context: &Context, memory: &Path) -> Result<BTreeSet<Entry>> {
    let mut listed = BTreeSet::new();
    let directory = memory.join(Catalog::Decisions.directory());
    for row in catalog::index(memory, Catalog::Decisions)?.rows {
        let source = fs::read_to_string(memory.join(&row.detail))?;
        for line in Record(&source).section(record::EXCEPTIONS) {
            for link in exception_links(line) {
                listed.insert(Entry {
                    decision: row.id.clone(),
                    rule: link.name,
                    file: target(context, &directory, &link.path)?,
                });
            }
        }
    }
    Ok(listed)
}
fn carried(context: &Context, files: &[PathBuf]) -> Result<BTreeSet<Entry>> {
    let mut carried = BTreeSet::new();
    for found in in_parallel(files, |path| exceptions_in(context, path))? {
        carried.extend(found?);
    }
    Ok(carried)
}
fn exceptions_in(context: &Context, path: &Path) -> Result<Vec<Entry>> {
    let file = crate::system_access::fs_with_context::resolve(&context.root.join(path))?;
    let Ok(source) = String::from_utf8(fs::read(&file)?) else {
        return Ok(Vec::new());
    };
    let found = crate::structural_lint::source_parsers::exceptions(&file, &source)?;
    Ok(found
        .into_iter()
        .map(|exception| Entry {
            decision: exception.decision,
            rule: exception.rule,
            file: file.clone(),
        })
        .collect())
}
