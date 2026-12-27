use super::analysis::Resolvers;
use crate::structural_lint::architecture::contract_rules::Issue;
use crate::structural_lint::architecture::extraction::References;
use anyhow::Result;
use std::{collections::BTreeMap, path::PathBuf};

pub(super) fn visibility_issues(
    resolvers: &Resolvers<'_>,
    sources: &BTreeMap<PathBuf, References>,
) -> Result<Vec<Issue>> {
    let unopened = resolvers.unopened()?.into_iter().map(|item| Issue {
        path: item.file.into(),
        line: Some(item.line),
        message: format!(
            "{name} is pub, but the entry {entry} does not open it with pub use; write pub(super), or no modifier when only this file uses it, and open it in the entry only when it is part of the directory's API",
            name = item.name,
            entry = item.entry.display()
        ),
    });
    let named = sources.iter().flat_map(|(path, references)| {
        references.path_visibilities.iter().map(|found| Issue {
            path: path.clone(),
            line: Some(found.line),
            message: format!(
                "{written} names a directory by its path; write pub(super), pub on a field or a method, or pub on an item the entry opens",
                written = found.written
            ),
        })
    });
    Ok(unopened.chain(named).collect())
}
