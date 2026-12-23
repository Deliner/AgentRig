// DECISION: D016
// DECISION: D015
// DECISION: D005
use super::affected_checks::{self, Scope};
use super::check::{self, CheckRun, Outcome};
use super::checked_files::{files, included};
use super::options::{Options, Source};
use super::revision_export::export_revision;
use super::staged;
use crate::project_memory::{Attempt, Input, native_index};
use crate::shared::console;
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::{Check, CheckKind, Context};
use crate::shared::vcs::Repository;
use anyhow::{Result, ensure};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const CHANGED_INDEX: &str = "checked index inputs changed during the run; repeat it, and if they change again, repair the check that edits its export";
const CHANGED_REVISION: &str =
    "checked revision inputs changed; repair the check so it preserves its source inputs";

pub fn branch(root: &Path, base: &str) -> Result<i32> {
    let source = Source::Branch { base };
    selected(root, Options { source, only: None })
}

pub fn selected(root: &Path, options: Options<'_>) -> Result<i32> {
    let Options { source, only } = options;
    let (mut snapshot, input) = prepare(root, source)?;
    let tree = snapshot.as_ref().map(|dir| dir.path()).unwrap_or(root);
    let mut context = crate::project_config::settings_load::load(tree)?;
    ensure!(
        only.is_none_or(|id| context.config.checks.iter().any(|check| check.id == id)),
        "unknown check {}",
        only.unwrap_or_default()
    );
    context.runtime = fs::relative(root, &context.config.paths.runtime)?;
    context.caller.root = root.to_owned();
    let export = snapshot.take_if(|_| source.staged());
    let staged = export
        .map(|export| staged::reuse(root, export, &mut context))
        .transpose()?;
    let mut attempt = Attempt::start(&context, root, input, only)?;
    let code = execute_checks(&context, root, &mut attempt, options)?;
    let stable = attempt.finish(&context, root, code)?;
    let changed = match source {
        Source::Worktree | Source::Branch { .. } => return Ok(code),
        Source::Index => CHANGED_INDEX,
        Source::Revision(_) => CHANGED_REVISION,
    };
    ensure!(stable, changed);
    if let Some(staged) = staged {
        staged.record()?;
    }
    Ok(code)
}

fn prepare(root: &Path, source: Source<'_>) -> Result<(Option<TempDir>, Input)> {
    match source {
        Source::Worktree | Source::Branch { .. } => Ok((None, Input::Worktree)),
        Source::Index => {
            let index = native_index(root)?;
            Ok((Some(staged::export(root)?), Input::Index(index)))
        }
        Source::Revision(reference) => {
            let repository = Repository::require(root, "revision checking")?;
            let revision = repository.resolve(reference)?;
            let snapshot = export_revision(&repository, &revision)?;
            Ok((Some(snapshot), Input::Revision(revision)))
        }
    }
}

fn execute_checks(
    context: &Context,
    root: &Path,
    attempt: &mut Attempt,
    options: Options<'_>,
) -> Result<i32> {
    let files = files(context)?;
    let changes = affected_checks::changes(root, options.source)?;
    for check in context
        .config
        .checks
        .iter()
        .filter(|check| options.only.is_none_or(|id| check.id == id))
    {
        if let Some(reason) = skip_reason(check, &files, options.source)? {
            console::stdout(format!("SKIP [{}]: {reason}", check.id));
            continue;
        }
        let targets = match affected(check, &changes, attempt)? {
            Scope::Full => Vec::new(),
            Scope::Only(targets) if targets.is_empty() => continue,
            Scope::Only(targets) => targets,
        };
        let selected = Selected {
            root,
            targets: &targets,
        };
        if let Some(code) = execute_selected(context, selected, check, attempt)? {
            return Ok(code);
        }
    }
    Ok(0)
}

fn affected(
    check: &Check,
    changes: &Scope<PathBuf>,
    attempt: &mut Attempt,
) -> Result<Scope<String>> {
    let scope = affected_checks::targets(check, changes)?;
    if let Scope::Only(targets) = &scope {
        attempt.selective()?;
        console::stdout(format!("SELECT [{}]: {targets:?}", check.id));
    }
    Ok(scope)
}

fn skip_reason(
    check: &Check,
    files: &[PathBuf],
    source: Source<'_>,
) -> Result<Option<&'static str>> {
    let applies = included(check, files)?.next().is_some();
    let merge_check = match check.kind {
        CheckKind::Tools => true,
        CheckKind::Command | CheckKind::Lint | CheckKind::Ledger => false,
    };
    let commit_of_merge_check = source.staged() && merge_check;
    Ok(match (applies, commit_of_merge_check) {
        (false, _) => Some("no selected files"),
        (true, true) => Some("checked before merge"),
        (true, false) => None,
    })
}

struct Selected<'a> {
    root: &'a Path,
    targets: &'a [String],
}

fn execute_selected(
    context: &Context,
    selected: Selected<'_>,
    check: &Check,
    attempt: &mut Attempt,
) -> Result<Option<i32>> {
    let rerun = attempt.rerun(selected.root, &check.id);
    let input = CheckRun {
        root: selected.root,
        revision: attempt.exported_revision(),
        targets: selected.targets,
    };
    let Outcome { code, broken } = check::checked(context, input, check, &rerun);
    attempt.checked(check, code, rerun)?;
    let passed = code == 0;
    if passed {
        console::stdout(format!("PASS [{}]", check.id));
        return Ok(None);
    }
    let stop = broken || code >= 128 || !check.warning;
    Ok(stop.then_some(code))
}
