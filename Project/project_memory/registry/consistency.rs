use super::catalog::{self, Catalog, Row};
use super::mentions::{Numbers, Searched, refuse_cancelled};
use super::source::{Invariant, Sources};
use super::{exceptions, marks, oracles, record};
use crate::project_memory::documents::{link, sections, target};
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::{Result, ensure};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub fn check(context: &Context, searched: &Searched<'_>) -> Result<()> {
    let files = searched.files;
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    let numbers = Numbers::read(&memory)?;
    for catalog in Catalog::ALL {
        own(&memory, &catalog.index())?;
    }
    let decisions = catalog::index(&memory, Catalog::Decisions)?.rows;
    for row in &decisions {
        let path = detail(context, &memory, row, Catalog::Decisions)?;
        record::check(&path, row)?;
    }
    reject_unindexed(&memory, Catalog::Decisions, &decisions)?;
    refuse_cancelled(searched, &numbers)?;
    let marked = marks::Marked {
        numbers: &numbers,
        decisions: &decisions,
    };
    marks::check(context, files, &marked)?;
    exceptions::check(context, &memory, files)?;
    invariants(context, &memory, files)
}

fn detail(context: &Context, memory: &Path, row: &Row, catalog: Catalog) -> Result<PathBuf> {
    ensure!(
        row.detail == catalog.detail(&row.id),
        "{}: detail path does not match ID",
        row.id
    );
    target(context, memory, &row.detail)?;
    own(memory, &row.detail)
}

fn own(memory: &Path, name: &str) -> Result<PathBuf> {
    let path = memory.join(name);
    ensure!(
        fs::resolve(&path)? == path,
        "{name}: a registry file is stored in the memory directory under exactly this name, not reached through a symbolic link"
    );
    Ok(path)
}

fn reject_unindexed(memory: &Path, catalog: Catalog, rows: &[Row]) -> Result<()> {
    let known: HashSet<&str> = rows.iter().map(|row| row.detail.as_str()).collect();
    let directory = catalog.directory();
    let Some(entries) = fs::present(fs::read_dir(memory.join(directory)))? else {
        return Ok(());
    };
    for entry in entries {
        let path = entry?.path();
        let numeric = path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()));
        if numeric {
            let name = path
                .file_name()
                .ok_or_else(|| anyhow::anyhow!("detail path has no file name"))?
                .to_string_lossy();
            ensure!(
                known.contains(format!("{directory}/{name}").as_str()),
                "unindexed detail {}",
                path.display()
            );
        }
    }
    Ok(())
}

fn invariants(context: &Context, memory: &Path, files: &[PathBuf]) -> Result<()> {
    let rows = catalog::index(memory, Catalog::Invariants)?.rows;
    for row in &rows {
        let path = detail(context, memory, row, Catalog::Invariants)?;
        let source = sections(&path, &["Predicate", "Oracle", record::WHY])?;
        record::headed(&source, row, Catalog::Invariants)?;
    }
    reject_unindexed(memory, Catalog::Invariants, &rows)?;
    let mut sources = Sources::default();
    let mut crates = oracles::CrateModules::new(files);
    let mut discoveries = Vec::new();
    for row in &rows {
        let oracle = link(&row.cells[2])?;
        let path = target(context, memory, &oracle.path)?;
        let source = sources
            .inspect(&path)?
            .ok_or_else(|| anyhow::anyhow!("{}: unsupported oracle source language", row.id))?;
        let id = &row.id;
        let linked = oracles::Linked {
            path: &path,
            source,
        };
        ensure!(
            oracles::marked(context, id, linked, &mut crates)?,
            "{}: marked oracle function {} missing, ambiguous or, in Rust, without a test attribute",
            row.id,
            oracle.name
        );
        let function = &oracle.name;
        let invariant = Invariant { id, function };
        let discovery = oracles::validate(context, invariant, &path)?;
        oracles::unshared(context, &discovery, &mut crates, &mut sources)?;
        discoveries.push(discovery);
    }
    oracles::discover(context, &discoveries)
}
