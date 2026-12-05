// DECISION: D020
// DECISION: D215
// DECISION: D236
// DECISION: D245
use super::{cards::PLAN, format, invariant_history, revision_memory::Snapshot, source::Sources};
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::Context;
use crate::shared::vcs::Repository;
use anyhow::{Context as _, Result, ensure};
use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
};

#[derive(Default)]
pub struct Committed {
    pub decisions: HashSet<String>,
    pub planned: BTreeSet<String>,
}
struct Revisions {
    parents: Vec<String>,
    fork: Option<String>,
}

pub fn check(
    context: &Context,
    root: &Path,
    candidate: Option<&str>,
    sources: &mut Sources,
) -> Result<Committed> {
    let Some(repository) = Repository::discover(root)? else {
        return Ok(Committed::default());
    };
    let Revisions { parents, fork } = revisions(context, &repository, candidate)?;
    let unlisted = fork.as_ref().filter(|fork| !parents.contains(fork));
    let mut committed = Committed::default();
    let mut at_fork = None;
    for revision in parents.iter().chain(unlisted) {
        let mut prior = Snapshot::load(context, &repository, revision)?;
        committed
            .decisions
            .extend(check_revision(context, &mut prior)?);
        let parent = parents.contains(revision);
        if parent {
            committed.planned.extend(prior.names(PLAN));
        }
        let forked = fork.as_ref().is_some_and(|fork| fork == revision);
        if forked {
            at_fork = Some(prior);
        }
    }
    if let Some(prior) = at_fork {
        invariant_history::check(context, prior, sources)?;
    }
    Ok(committed)
}

fn revisions(
    context: &Context,
    repository: &Repository<'_>,
    candidate: Option<&str>,
) -> Result<Revisions> {
    let (parents, tip) = match candidate {
        Some(revision) => (repository.parents(revision)?, Some(revision.to_owned())),
        None => {
            let head = repository.head()?;
            (head.iter().cloned().collect(), head)
        }
    };
    let fork = match tip {
        Some(tip) => repository.fork(crate::shared::vcs::Revisions {
            from: &context.config.git.base,
            to: &tip,
        })?,
        None => None,
    };
    Ok(Revisions { parents, fork })
}

fn check_revision(context: &Context, prior: &mut Snapshot<'_>) -> Result<Vec<String>> {
    let Some(rows) = prior.table("Decisions.md", format::Catalog::Decisions)? else {
        return Ok(Vec::new());
    };
    let paths: Vec<String> = rows.iter().map(|old| prior.path(&old.detail)).collect();
    prior.read_ahead(&paths)?;
    let mut details = Vec::new();
    for path in &paths {
        let detail = prior.text(path)?;
        details.push(detail.with_context(|| format!("cannot read committed memory {path}"))?);
    }
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    let current = format::table(&memory.join("Decisions.md"), format::Catalog::Decisions)?;
    let mut kept = Vec::new();
    for (old, detail) in rows.into_iter().zip(details) {
        let row = current
            .iter()
            .find(|row| row.id == old.id)
            .with_context(|| format!("{}: committed decision cannot be removed", old.id))?;
        kept.push(old.id.clone());
        preserve(old, row, &detail, &memory)?;
    }
    Ok(kept)
}

fn preserve(old: format::Row, row: &format::Row, prior_detail: &str, memory: &Path) -> Result<()> {
    ensure!(
        row.detail == old.detail && row.cells[1] == old.cells[1],
        "{}: committed decision identity cannot change",
        old.id
    );
    let current_detail = fs::read_to_string(memory.join(&row.detail))?;
    ensure!(
        current_detail == prior_detail,
        "{}: committed decision detail cannot change; supersede with a new decision",
        old.id
    );
    Ok(())
}
