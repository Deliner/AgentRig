// DECISION: D213
use super::branch::Branch;
use super::content::{Changed, Content, Trees, committed};
use super::coverage::Coverage;
use super::exceptions::{Added, added};
use super::record::Record;
use super::replay::replay;
use super::standing::{Claimed, Stage, Standing};
use super::waiting::{Judge, Waiting};
use crate::project_config::runtime_records::{mode, mode_in, records_in};
use crate::settings_model::project_model::{Context, FILE as PROJECT, Mode};
use crate::structural_lint::source_parsers::holds_exceptions;
use crate::system_access::vcs::{Repository, Revisions, Staging};
use anyhow::{Context as _, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Unsettled {
    pub files: Vec<Waiting>,
    pub exceptions: Vec<Added>,
}
impl Unsettled {
    pub fn nothing(&self) -> bool {
        self.files.is_empty() && self.exceptions.is_empty()
    }
}

pub struct Review<'a> {
    context: &'a Context,
    repository: &'a Repository<'a>,
    branch: Branch,
    mode: Mode,
    records: PathBuf,
    record: Record,
}
impl<'a> Review<'a> {
    pub fn open(context: &'a Context, repository: &'a Repository<'a>) -> Result<Self> {
        let branch = Branch::of(repository, &context.config.git.base)?;
        let runtime = recorded_runtime(context, repository, branch.fork.as_deref())?;
        let records = records_in(&context.root, &runtime)?;
        Ok(Self {
            context,
            repository,
            branch,
            mode: stricter_mode(context, &runtime)?,
            record: Record::read(&records)?,
            records,
        })
    }

    pub fn staged(&self) -> Result<Unsettled> {
        let committed = committed(self.repository)?;
        let index = self.repository.index()?;
        let trees = Trees {
            before: &committed,
            after: &index,
        };
        let changes = trees.changes(self.repository.staged_changes()?);
        let judge = Judge::of(self.context, self.mode, &committed)?;
        let mut files = Vec::new();
        for changed in &changes {
            let Some(waiting) = judge.waiting(self.repository, changed)? else {
                continue;
            };
            let standing = self.standing(&changed.path)?;
            let approved = standing.coverage().holds(&changed.change.after);
            let refused = !approved || !self.forward(changed)?;
            if refused {
                files.push(waiting);
            }
        }
        let mut exceptions = Vec::new();
        for (path, added) in by_path(added(self.repository, &changes)?) {
            exceptions.extend(self.standing(&path)?.lacking(added));
        }
        Ok(Unsettled { files, exceptions })
    }

    pub fn branched(&self) -> Result<Unsettled> {
        let (Some(fork), Some(head)) = (&self.branch.fork, &self.branch.head) else {
            return Ok(Unsettled::default());
        };
        let forked = self.repository.tree(fork)?;
        let tip = self.repository.tree(head)?;
        let trees = Trees {
            before: &forked,
            after: &tip,
        };
        let changes = trees.changes(self.repository.changed_paths(Revisions {
            from: fork,
            to: head,
        })?);
        let judge = Judge::of(self.context, self.mode, &forked)?;
        let mut files = Vec::new();
        for changed in &changes {
            let Some(waiting) = judge.waiting(self.repository, changed)? else {
                continue;
            };
            let unsettled = !self.settled(&judge, changed)?;
            if unsettled {
                files.push(waiting);
            }
        }
        let mut exceptions = Vec::new();
        for (path, added) in by_path(added(self.repository, &changes)?) {
            exceptions.extend(self.standing(&path)?.unsettled(added));
        }
        Ok(Unsettled { files, exceptions })
    }

    pub fn pending(&self) -> Result<Unsettled> {
        let paths = changed_files(self.repository)?;
        let protection = &self.context.protection;
        let (stored, hashed): (Vec<String>, Vec<String>) =
            paths.iter().cloned().partition(|path| {
                let path = Path::new(path);
                holds_exceptions(path) || protection.holds_lint(path)
            });
        let current = self.repository.stageable(Staging {
            stored: &stored,
            hashed: &hashed,
        })?;
        let committed = committed(self.repository)?;
        let trees = Trees {
            before: &committed,
            after: &current,
        };
        let changes = trees.changes(paths);
        let judge = Judge::of(self.context, self.mode, &committed)?;
        let mut files = Vec::new();
        for changed in &changes {
            files.extend(judge.touching(self.repository, changed)?);
        }
        Ok(Unsettled {
            files,
            exceptions: added(self.repository, &changes)?,
        })
    }

    pub fn grant(mut self, pending: &Unsettled) -> Result<Unsettled> {
        for waiting in &pending.files {
            let Changed { path, change } = &waiting.changed;
            let approvals = self.standing(path)?.grant_pending(change);
            self.record.replace(path, approvals);
        }
        for (path, added) in by_path(pending.exceptions.clone()) {
            let standing = self.standing(&path)?;
            let lacking = standing.lacking(added);
            self.record
                .replace(&path, standing.except(lacking, Stage::Pending));
        }
        let mut committed = self.branched()?;
        committed.files.retain(|waiting| {
            let mut changed = pending.files.iter().map(|own| &own.changed.path);
            !changed.any(|path| *path == waiting.changed.path)
        });
        for waiting in &committed.files {
            let Changed { path, change } = &waiting.changed;
            let approvals = self.standing(path)?.grant_committed(change);
            self.record.replace(path, approvals);
        }
        for (path, added) in by_path(committed.exceptions.clone()) {
            let standing = self.standing(&path)?;
            self.record
                .replace(&path, standing.except(added, Stage::Committed));
        }
        self.record.write(&self.records)?;
        Ok(committed)
    }

    fn standing(&self, path: &str) -> Result<Standing> {
        let approvals = self.record.approvals(path);
        Standing::of(self.repository, &self.branch, Claimed { path, approvals })
    }

    fn settled(&self, judge: &Judge<'_>, changed: &Changed) -> Result<bool> {
        let backward = !self.forward(changed)?;
        if backward {
            return Ok(false);
        }
        let standing = self.standing(&changed.path)?;
        let coverage = standing.coverage();
        let reached = coverage.reaches(&changed.change.after);
        if reached {
            return Ok(true);
        }
        self.replayed(judge, changed, coverage)
    }

    fn replayed(&self, judge: &Judge<'_>, changed: &Changed, coverage: &Coverage) -> Result<bool> {
        let mut content = changed.change.before.clone();
        for step in &coverage.steps {
            let introduced = Changed {
                path: changed.path.clone(),
                change: step.change.clone(),
            };
            let permitted = step.covered || judge.waiting(self.repository, &introduced)?.is_none();
            let next = replay(self.repository, &content, &step.change)?;
            let (true, Some(next)) = (permitted, next) else {
                return Ok(false);
            };
            content = next;
        }
        Ok(content == changed.change.after)
    }

    // DECISION: D218
    fn forward(&self, changed: &Changed) -> Result<bool> {
        let other = self.context.protection.pin() != Some(Path::new(&changed.path));
        if other {
            return Ok(true);
        }
        let Some(from) = changed.change.before.text(self.repository)? else {
            return Ok(true);
        };
        let Some(to) = changed.change.after.text(self.repository)? else {
            return Ok(false);
        };
        self.repository.ancestor(Revisions {
            from: from.trim(),
            to: to.trim(),
        })
    }
}

// DECISION: D246
fn stricter_mode(context: &Context, forked_runtime: &str) -> Result<Mode> {
    match mode_in(&context.root, forked_runtime)? {
        Mode::Slave => Ok(Mode::Slave),
        Mode::Master => mode(context),
    }
}

fn recorded_runtime(
    context: &Context,
    repository: &Repository<'_>,
    fork: Option<&str>,
) -> Result<String> {
    let current = || context.committed.runtime.clone();
    let Some(fork) = fork else {
        return Ok(current());
    };
    let tree = repository.tree(fork)?;
    let Some(source) = Content::of(tree.get(PROJECT)).text(repository)? else {
        return Ok(current());
    };
    let settings: serde_json::Value = crate::settings_model::strict_yaml::decode(&source)
        .with_context(|| format!("{PROJECT} at {fork}"))?;
    Ok(context.committed.recorded_in(&settings).runtime)
}

fn changed_files(repository: &Repository<'_>) -> Result<Vec<String>> {
    let status = repository.run(&[
        "status",
        "--porcelain=v1",
        "-z",
        "--untracked-files=all",
        "--no-renames",
    ])?;
    Ok(String::from_utf8(status)?
        .split('\0')
        .filter_map(|entry| entry.get(3..))
        .map(str::to_owned)
        .collect())
}

fn by_path(added: Vec<Added>) -> BTreeMap<String, Vec<Added>> {
    let mut grouped: BTreeMap<String, Vec<Added>> = BTreeMap::new();
    for item in added {
        grouped
            .entry(item.path().to_owned())
            .or_default()
            .push(item);
    }
    grouped
}
