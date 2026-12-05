// DECISION: D213
use super::exceptions::{self, Added, Contents, Key};
use crate::command_runner::sandbox::catalog_run;
use crate::shared::atomic_files::{Overlay, load_json, save_json_creating_parent};
use crate::shared::console;
use crate::shared::project_model::{Context, FILE as PROJECT, Protection};
use crate::shared::vcs::{Entry, FileKind, Repository, Revisions};
use crate::structural_lint::lint_files;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const RECORD: &str = "approved";

// DECISION: D220
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Record {
    files: BTreeMap<String, Content>,
    exceptions: Vec<Key>,
}
// DECISION: D250
pub enum Guarded {
    Exited(i32),
    Unapproved(String),
}
pub struct Approved {
    files: Vec<String>,
    exceptions: Vec<String>,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Content {
    Staged { kind: FileKind, object: String },
    Deleted,
}
impl Content {
    fn of(index: &BTreeMap<String, Entry>, path: &str) -> Self {
        index.get(path).map_or(Self::Deleted, |entry| Self::Staged {
            kind: entry.kind,
            object: entry.object.clone(),
        })
    }
}

pub(super) fn record_path(context: &Context) -> Result<PathBuf> {
    Ok(crate::project_config::runtime_records::records(context)?.join(RECORD))
}

// DECISION: D265
pub fn approve(context: &Context, renew: fn(&Context) -> Result<()>) -> Result<i32> {
    // DECISION: D267
    let requested = catalog_run(&context.root)?;
    ensure!(
        !requested,
        "approve is the user's own confirmation and does not run inside a catalog command"
    );
    let repository = Repository::require(&context.root, "approve")?;
    let mirror = super::proposal::mirror(context)?;
    let overlay = Overlay {
        mirror: &mirror,
        root: &context.root,
    };
    // DECISION: D266
    // DECISION: D267
    let alone = || Ok(found(context, &repository)?.approved.nothing());
    if let Some(code) = super::proposal::run_operation(context, &overlay, alone)? {
        return Ok(code);
    }
    // DECISION: D218
    super::pin::install(context, &repository, &overlay)?;
    let applied = overlay.apply()?;
    let loaded = crate::project_config::settings_load::load(&context.root);
    let reloaded = match loaded.and_then(|reloaded| renew(&reloaded).map(|()| reloaded)) {
        Ok(reloaded) => reloaded,
        Err(error) => {
            applied.restore()?;
            return Err(error.context(
                "the proposal leaves the configuration invalid; the previous files are restored and the proposal is kept",
            ));
        }
    };
    let approved = record(&reloaded, &repository)?;
    applied.commit()?;
    approved.report();
    Ok(0)
}

impl Approved {
    fn nothing(&self) -> bool {
        self.files.is_empty() && self.exceptions.is_empty()
    }
    fn report(&self) {
        let Self { files, exceptions } = self;
        let none = self.nothing();
        if none {
            console::stdout("no change of protected files and no new lint exception to approve");
        }
        let changed = !files.is_empty();
        if changed {
            console::stdout(format!("approved; stage and commit: {}", files.join(", ")));
        }
        let excepted = !exceptions.is_empty();
        if excepted {
            console::stdout(format!(
                "approved new lint exceptions; stage and commit:\n{}",
                exceptions.join("\n")
            ));
        }
    }
}

pub fn record(context: &Context, repository: &Repository<'_>) -> Result<Approved> {
    let Found { record, approved } = found(context, repository)?;
    save_json_creating_parent(&record_path(context)?, &record)?;
    Ok(approved)
}

struct Found {
    record: Record,
    approved: Approved,
}

fn found(context: &Context, repository: &Repository<'_>) -> Result<Found> {
    let status = repository.run(&[
        "status",
        "--porcelain=v1",
        "-z",
        "--untracked-files=all",
        "--no-renames",
    ])?;
    let changed: Vec<String> = String::from_utf8(status)?
        .split('\0')
        .filter_map(|entry| entry.get(3..))
        .map(str::to_owned)
        .collect();
    let stageable = exceptions::stageable(repository, &changed)?;
    let committed = committed(repository)?;
    let contents = Contents {
        current: &stageable,
        committed: &committed,
    };
    let added = exceptions::added(repository, &changed, contents)?;
    let files: Vec<String> = changed
        .into_iter()
        .filter(|path| context.protection.touched(Path::new(path)))
        .collect();
    let record = Record {
        files: files
            .iter()
            .map(|path| (path.clone(), Content::of(&stageable, path)))
            .collect(),
        exceptions: added.iter().map(|found| found.key.clone()).collect(),
    };
    let exceptions: Vec<String> = added.iter().map(Added::describe).collect();
    Ok(Found {
        record,
        approved: Approved { files, exceptions },
    })
}

fn committed(repository: &Repository<'_>) -> Result<BTreeMap<String, Entry>> {
    match repository.head()? {
        Some(head) => repository.tree(&head),
        None => Ok(BTreeMap::new()),
    }
}

// DECISION: D246
// DECISION: D261
fn awaiting<'p>(
    context: &Context,
    repository: &Repository<'_>,
    contents: Contents<'_>,
    staged: &'p [String],
) -> Result<Vec<&'p String>> {
    let mode = crate::project_config::runtime_records::mode(context)?;
    let mut waiting = Vec::new();
    for path in staged {
        let waits = context.protection.awaits_approval(Path::new(path), mode)
            || repoints_lint(repository, contents, path)?;
        if waits {
            waiting.push(path);
        }
    }
    Ok(waiting)
}

// DECISION: D261
fn repoints_lint(repository: &Repository<'_>, contents: Contents<'_>, path: &str) -> Result<bool> {
    let other = path != PROJECT;
    if other {
        return Ok(false);
    }
    let sides = [contents.committed, contents.current];
    let compared = sides.iter().all(|side| side.contains_key(path));
    Ok(!compared || !lint_files::keeps_lint_selected(repository, Path::new(PROJECT))?)
}

pub(super) fn guard(context: &Context, repository: &Repository<'_>) -> Result<Option<String>> {
    let staged = repository.staged_changes()?;
    let index = repository.index()?;
    let committed = committed(repository)?;
    let contents = Contents {
        current: &index,
        committed: &committed,
    };
    let added = exceptions::added(repository, &staged, contents)?;
    let protected = awaiting(context, repository, contents, &staged)?;
    let unchanged = protected.is_empty() && added.is_empty();
    if unchanged {
        return Ok(None);
    }
    let record: Record = load_json(&record_path(context)?)?.unwrap_or_default();
    let review = Review {
        repository,
        index,
        committed,
        approved: record.files,
    };
    let refused = review.refused(&context.protection, protected)?;
    let exceptions: Vec<String> = exceptions::unapproved(added, &record.exceptions)
        .iter()
        .map(Added::describe)
        .collect();
    let accepted = refused.is_empty() && exceptions.is_empty();
    if accepted {
        return Ok(None);
    }
    Ok(Some(unapproved(&refused, &exceptions)))
}

struct Review<'a, 'r> {
    repository: &'a Repository<'r>,
    index: BTreeMap<String, Entry>,
    committed: BTreeMap<String, Entry>,
    approved: BTreeMap<String, Content>,
}
impl Review<'_, '_> {
    fn refused<'p>(&self, protection: &Protection, paths: Vec<&'p String>) -> Result<Vec<&'p str>> {
        let mut refused = Vec::new();
        for path in paths {
            let unapproved = !self.accepted(protection, path)?;
            if unapproved {
                refused.push(path.as_str());
            }
        }
        Ok(refused)
    }
    fn accepted(&self, protection: &Protection, path: &str) -> Result<bool> {
        let file = Path::new(path);
        let approved = self.approved.get(path) == Some(&Content::of(&self.index, path));
        // DECISION: D218
        let pinned = protection.pin() == Some(file);
        if pinned {
            let replaces = approved && self.committed.contains_key(path);
            return if replaces {
                forward(self.repository, &self.index, path)
            } else {
                Ok(approved)
            };
        }
        // DECISION: D226
        // DECISION: D261
        let tightening = protection.lint() == file && !approved;
        if tightening {
            let kept = self.committed.contains_key(path) && self.index.contains_key(path);
            return Ok(kept && lint_files::only_tightens(self.repository, file)?);
        }
        Ok(approved)
    }
}

// DECISION: D250
fn unapproved(refused: &[&str], exceptions: &[String]) -> String {
    let mut reasons = Vec::new();
    let files = !refused.is_empty();
    if files {
        reasons.push(format!(
            "the user has not approved the staged content of the protected enforcement files {}, or an approved pin does not descend from the committed one; without approval staged lint settings may only add rules, lower thresholds, raise levels and remove exclusions or allowances",
            refused.join(", ")
        ));
    }
    // DECISION: D220
    let excepted = !exceptions.is_empty();
    if excepted {
        reasons.push(format!(
            "the user has not approved these new lint exceptions, each shown as file:line, decision, rule and the line it lifts:\n{}\n",
            exceptions.join("\n")
        ));
    }
    reasons.join("; ")
}

fn forward(
    repository: &Repository<'_>,
    index: &BTreeMap<String, Entry>,
    path: &str,
) -> Result<bool> {
    let removed = !index.contains_key(path);
    if removed {
        return Ok(false);
    }
    let revision = |source: &str| -> Result<String> {
        let bytes = repository.read(source, Path::new(path))?;
        Ok(String::from_utf8(bytes)?.trim().to_owned())
    };
    let from = revision("HEAD")?;
    let to = revision("")?;
    repository.ancestor(Revisions {
        from: &from,
        to: &to,
    })
}
