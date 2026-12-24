// DECISION: D016
// DECISION: D015
// DECISION: D005
use super::affected_checks::{self, Scope};
use super::check::{self, CheckRun, Outcome};
use super::checked_files::{files, included};
use super::options::{Options, Source};
use super::revision_export::export_revision;
use super::staged;
use super::test_map;
use crate::project_config::settings_load::load;
use crate::project_memory::{Attempt, Input, native_index};
use crate::settings_model::project_model::{Check, CheckKind, Context, module};
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::Repository;
use anyhow::{Result, ensure};
use std::path::{Path, PathBuf};

const CHANGED_INDEX: &str = "checked index inputs changed during the run; repeat it, and if they change again, repair the check that edits its export, or commit or ignore the file it adds there";
const CHANGED_REVISION: &str = "checked revision inputs changed; repair the check so it preserves its source inputs, or commit or ignore the file it adds";

pub fn branch(root: &Path, base: &str) -> Result<i32> {
    let skipped = Repository::require(root, "merge checking")?.skipped_files()?;
    ensure!(
        skipped.is_empty(),
        "the working tree leaves out files of the branch, so its checks would not see them: {}; run `git sparse-checkout disable` and retry",
        skipped.join(", ")
    );
    let source = Source::Branch { base };
    selected(root, Options { source, only: None })
}

pub fn selected(root: &Path, options: Options<'_>) -> Result<i32> {
    match options.source {
        Source::Worktree | Source::Branch { .. } => worktree(root, options),
        Source::Index => index(root, options),
        Source::Revision(reference) => revision(root, reference, options),
    }
}

fn worktree(root: &Path, options: Options<'_>) -> Result<i32> {
    let context = checkable(load(root)?, root, options.only)?;
    let verdict = judged(&context, root, Input::Worktree, options)?;
    Ok(verdict.code)
}

fn index(root: &Path, options: Options<'_>) -> Result<i32> {
    let input = Input::Index(native_index(root)?);
    let export = staged::export(root)?;
    let mut context = checkable(load(export.path())?, root, options.only)?;
    let staged = staged::reuse(export, &mut context)?;
    let verdict = judged(&context, root, input, options)?;
    ensure!(verdict.stable, CHANGED_INDEX);
    staged.record()?;
    Ok(verdict.code)
}

fn revision(root: &Path, reference: &str, options: Options<'_>) -> Result<i32> {
    let repository = Repository::require(root, "revision checking")?;
    let revision = repository.resolve(reference)?;
    let export = export_revision(&repository, &revision)?;
    let context = checkable(load(export.path())?, root, options.only)?;
    let verdict = judged(&context, root, Input::Revision(revision), options)?;
    ensure!(verdict.stable, CHANGED_REVISION);
    Ok(verdict.code)
}

fn checkable(mut context: Context, root: &Path, only: Option<&str>) -> Result<Context> {
    let unchecked = context.config.checks.is_empty();
    ensure!(
        !unchecked,
        "{} configures no check, so nothing would be checked; configure at least one",
        module("checks")
    );
    let mut checks = context.config.checks.iter();
    ensure!(
        only.is_none_or(|id| checks.any(|check| check.id == id)),
        "unknown check {}",
        only.unwrap_or_default()
    );
    context.runtime = fs::relative(root, &context.config.paths.runtime)?;
    context.caller.root = root.to_owned();
    let reconciled = test_map::reconciled(&context, only)?;
    ensure!(
        reconciled,
        "the includes and affected groups of the checks do not fit the project; correct the findings above and repeat"
    );
    Ok(context)
}

struct Verdict {
    code: i32,
    stable: bool,
}

fn judged(context: &Context, root: &Path, input: Input, options: Options<'_>) -> Result<Verdict> {
    let mut attempt = Attempt::start(context, root, input, options.only)?;
    let code = execute_checks(context, root, &mut attempt, options)?;
    let stable = attempt.finish(context, root, code)?;
    Ok(Verdict { code, stable })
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
        let skipped = skipped(check, &files, options.source, attempt)?;
        if skipped {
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

fn skipped(
    check: &Check,
    files: &[PathBuf],
    source: Source<'_>,
    attempt: &mut Attempt,
) -> Result<bool> {
    let applies = included(check, files)?.next().is_some();
    let merge_check = match check.kind {
        CheckKind::Tools => true,
        CheckKind::Command | CheckKind::Lint | CheckKind::Ledger => false,
    };
    let commit_of_merge_check = source.staged() && merge_check;
    let reason = match (applies, commit_of_merge_check) {
        (false, _) => "no selected files",
        (true, true) => {
            attempt.selective()?;
            "checked before merge"
        }
        (true, false) => return Ok(false),
    };
    console::stdout(format!("SKIP [{}]: {reason}", check.id));
    Ok(true)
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
