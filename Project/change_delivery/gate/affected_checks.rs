// DECISION: D035
use super::options::Source;
use crate::settings_model::paths::globs;
use crate::settings_model::project_model::Check;
use crate::system_access::vcs::{Repository, Revisions};
use anyhow::{Context, Result};
use globset::GlobSet;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

// DECISION: D284
pub(super) enum Scope<T> {
    Full,
    Only(Vec<T>),
}

pub(super) fn changes(root: &Path, source: Source<'_>) -> Result<Scope<PathBuf>> {
    let changes = match source {
        Source::Worktree | Source::Revision(_) => return Ok(Scope::Full),
        Source::Index => repository(root)?.staged_changes()?,
        Source::Branch { base } => {
            let repository = repository(root)?;
            repository.changed_paths(Revisions {
                from: &repository.tip(base)?,
                to: "HEAD",
            })?
        }
    };
    Ok(Scope::Only(
        changes.into_iter().map(PathBuf::from).collect(),
    ))
}

fn repository(root: &Path) -> Result<Repository<'_>> {
    Repository::discover(root)?.context("affected test selection requires a repository")
}

struct Group<'a> {
    include: GlobSet,
    targets: &'a [String],
}

pub(super) struct AffectedMap<'a> {
    groups: Vec<Group<'a>>,
}

impl<'a> AffectedMap<'a> {
    pub fn new(check: &'a Check) -> Result<Self> {
        let groups = check
            .affected
            .iter()
            .map(|group| {
                Ok(Group {
                    include: globs(&group.include)?,
                    targets: &group.targets,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { groups })
    }
    pub fn targets(&self, path: &Path) -> Option<Vec<&'a String>> {
        let mut matching = self
            .groups
            .iter()
            .filter(|group| group.include.is_match(path))
            .peekable();
        let matched = matching.peek().is_some();
        matched.then(|| matching.flat_map(|group| group.targets).collect())
    }
}

pub(super) fn targets(check: &Check, changes: &Scope<PathBuf>) -> Result<Scope<String>> {
    let changes = match changes {
        Scope::Full => return Ok(Scope::Full),
        Scope::Only(changes) => changes,
    };
    let unmapped = check.affected.is_empty();
    if unmapped {
        return Ok(Scope::Full);
    }
    let map = AffectedMap::new(check)?;
    let mut targets = BTreeSet::new();
    for path in changes {
        let Some(selected) = map.targets(path) else {
            return Ok(Scope::Full);
        };
        targets.extend(selected.into_iter().cloned());
    }
    Ok(Scope::Only(targets.into_iter().collect()))
}
