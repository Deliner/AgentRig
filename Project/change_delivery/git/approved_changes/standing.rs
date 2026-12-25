use super::branch::Branch;
use super::content::{Change, Changed};
use super::coverage::{Coverage, History};
use super::exceptions::{Added, Key, added, beyond};
use super::record::Approvals;
use crate::system_access::vcs::Repository;
use anyhow::Result;

pub(super) struct Claimed<'a> {
    pub path: &'a str,
    pub approvals: Approvals,
}

pub(super) struct Standing {
    coverage: Coverage,
    approvals: Approvals,
    introduced: Vec<Added>,
}
impl Standing {
    pub fn of(repository: &Repository<'_>, branch: &Branch, claimed: Claimed<'_>) -> Result<Self> {
        let Claimed { path, approvals } = claimed;
        let Approvals {
            since,
            contents,
            exceptions,
        } = approvals;
        let nothing = contents.is_empty() && exceptions.is_empty();
        let past = if nothing {
            Vec::new()
        } else {
            branch.before(repository, path, since.as_deref())?
        };
        let spent = introduced(repository, path, &past)?;
        let exceptions = beyond(exceptions, &spent);
        let before = History {
            granted: contents,
            introduced: past,
        };
        let contents = Coverage::of(repository, before)?.remaining;
        let steps = branch.since_fork(repository, path)?;
        let introduced = introduced(repository, path, &steps)?;
        let own = History {
            granted: contents.clone(),
            introduced: steps,
        };
        Ok(Self {
            coverage: Coverage::of(repository, own)?,
            approvals: Approvals {
                since: branch.fork.clone(),
                contents,
                exceptions,
            },
            introduced,
        })
    }
    pub fn coverage(&self) -> &Coverage {
        &self.coverage
    }
    pub fn grant_pending(self, change: &Change) -> Approvals {
        let held = self.coverage.holds(&change.after);
        let missing = if held {
            0
        } else {
            1 + self.coverage.uncovered(&change.after)
        };
        self.grant(change, missing)
    }
    pub fn grant_committed(self, change: &Change) -> Approvals {
        let missing = self.coverage.uncovered(&change.after).max(1);
        self.grant(change, missing)
    }
    fn grant(self, change: &Change, missing: usize) -> Approvals {
        let mut approvals = self.approvals;
        approvals
            .contents
            .extend(std::iter::repeat_n(change.clone(), missing));
        approvals
    }
    pub fn lacking(&self, pending: Vec<Added>) -> Vec<Added> {
        let unused = beyond(self.approvals.exceptions.clone(), &self.introduced);
        beyond(pending, &unused)
    }
    pub fn unsettled(&self, committed: Vec<Added>) -> Vec<Added> {
        let short = self.short();
        let approved = &self.approvals.exceptions;
        committed
            .into_iter()
            .filter(|item| named(&short, &item.key) || !approved.contains(&item.key))
            .collect()
    }
    pub fn except(self, refused: Vec<Added>, stage: Stage) -> Approvals {
        let short = self.short().into_iter();
        let mut keys: Vec<Key> = short
            .filter(|item| named(&refused, &item.key))
            .map(|item| item.key)
            .collect();
        let further = refused.into_iter().filter(|item| match stage {
            Stage::Pending => true,
            Stage::Committed => !named(&self.introduced, &item.key),
        });
        keys.extend(further.map(|item| item.key));
        let mut approvals = self.approvals;
        approvals.exceptions.extend(keys);
        approvals
    }
    fn short(&self) -> Vec<Added> {
        beyond(self.introduced.clone(), &self.approvals.exceptions)
    }
}
#[derive(Clone, Copy)]
pub(super) enum Stage {
    Pending,
    Committed,
}

fn named(found: &[Added], key: &Key) -> bool {
    found.iter().any(|item| item.key == *key)
}

fn introduced(repository: &Repository<'_>, path: &str, steps: &[Change]) -> Result<Vec<Added>> {
    let changes: Vec<Changed> = steps
        .iter()
        .map(|change| Changed {
            path: path.to_owned(),
            change: change.clone(),
        })
        .collect();
    added(repository, &changes)
}
