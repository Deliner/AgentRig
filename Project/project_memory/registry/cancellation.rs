use super::catalog::Catalog;
use super::mentions::mentioned;
use super::revision_memory::Snapshot;
use crate::settings_model::project_model::Context;
use crate::system_access::vcs::{Repository, Revisions};
use anyhow::Result;
use std::collections::BTreeSet;

pub fn unnamed_cancellations(
    context: &Context,
    repository: &Repository<'_>,
    commit: Revisions<'_>,
    message: &str,
) -> Result<Vec<String>> {
    let before = Snapshot::load(context, repository, commit.from)?;
    let after = Snapshot::load(context, repository, commit.to)?;
    let named: BTreeSet<&str> = mentioned(message).collect();
    let cancelled = Catalog::ALL.into_iter().flat_map(|catalog| {
        let kept = recorded(&after, catalog);
        let mut earlier = recorded(&before, catalog);
        earlier.retain(|id| !kept.contains(id));
        earlier
    });
    Ok(cancelled
        .filter(|id| !named.contains(id.as_str()))
        .collect())
}

fn recorded(memory: &Snapshot<'_>, catalog: Catalog) -> BTreeSet<String> {
    let names = memory.names(catalog.directory()).into_iter();
    names.filter_map(|name| catalog.recorded(&name)).collect()
}
