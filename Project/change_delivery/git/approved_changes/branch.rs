use super::content::Change;
use crate::system_access::vcs::{PathHistory, Repository, Revisions};
use anyhow::Result;

#[derive(Clone)]
pub(super) struct Branch {
    pub fork: Option<String>,
    pub head: Option<String>,
}
impl Branch {
    pub fn of(repository: &Repository<'_>, base: &str) -> Result<Self> {
        let Some(head) = repository.head()? else {
            return Ok(Self {
                fork: None,
                head: None,
            });
        };
        let fork = repository.fork(Revisions {
            from: base,
            to: &head,
        })?;
        Ok(Self {
            fork,
            head: Some(head),
        })
    }
    pub fn before(
        &self,
        repository: &Repository<'_>,
        path: &str,
        since: Option<&str>,
    ) -> Result<Vec<Change>> {
        let Some(until) = &self.fork else {
            return Ok(Vec::new());
        };
        steps(repository, PathHistory { path, since, until })
    }
    pub fn since_fork(&self, repository: &Repository<'_>, path: &str) -> Result<Vec<Change>> {
        let Some(until) = &self.head else {
            return Ok(Vec::new());
        };
        let since = self.fork.as_deref();
        steps(repository, PathHistory { path, since, until })
    }
}

fn steps(repository: &Repository<'_>, history: PathHistory<'_>) -> Result<Vec<Change>> {
    let replaced = repository.path_changes(history)?;
    Ok(replaced.into_iter().map(Change::from).collect())
}
