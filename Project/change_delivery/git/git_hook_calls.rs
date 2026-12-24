use super::approval;
use super::approval::Guarded;
use super::commit_message::{Update, unset};
use super::state;
use crate::command_runner::sandbox::catalog_run;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::Revisions;
use anyhow::Result;
use std::{
    io::{self, Read},
    path::Path,
};

const HEADS: &str = "refs/heads/";

// DECISION: D191
pub fn reset_state(context: &Context) -> Result<i32> {
    let repository = crate::system_access::vcs::Repository::require(&context.root, "state-reset")?;
    let (branch, _) = repository.commit_context()?;
    let feature = branch.starts_with(&context.config.git.prefix);
    let due = feature && !series_continues(context, &repository)?;
    if due {
        state::State::of(context)?.reset(&repository)?;
    }
    Ok(0)
}

fn series_continues(
    context: &Context,
    repository: &crate::system_access::vcs::Repository<'_>,
) -> Result<bool> {
    let path = repository.run(&["rev-parse", "--git-path", "sequencer/todo"])?;
    let path = context.root.join(String::from_utf8(path)?.trim());
    let steps = fs::present(fs::read_to_string(path))?.unwrap_or_default();
    let remaining = steps.lines().filter(|line| !line.is_empty()).count();
    Ok(remaining > 1)
}

// DECISION: D015
// DECISION: D191
pub fn guard_commit(context: &Context) -> Result<Guarded> {
    let settings = &context.config.git;
    let repository = crate::system_access::vcs::Repository::require(&context.root, "commit guard")?;
    let (branch, merge) = repository.commit_context()?;
    let base = settings.base.as_str();
    let prefix = settings.prefix.as_str();
    let feature = branch.starts_with(prefix);
    if feature {
        // DECISION: D213
        if let Some(reasons) = approval::guard(context, &repository)? {
            return Ok(Guarded::Unapproved(reasons));
        }
        let checked = state::State::of(context)?.guard(&repository);
        return checked.map(Guarded::Exited);
    }
    let base_merge = branch == base && merge;
    if base_merge {
        return Ok(Guarded::Exited(0));
    }
    console::stderr(format!(
        "direct commits on {base} are prohibited; create a {prefix} branch"
    ));
    Ok(Guarded::Exited(1))
}

pub fn guard_reference(root: &Path, phase: &str) -> Result<i32> {
    let no_validation_needed = phase != "prepared";
    if no_validation_needed {
        return Ok(0);
    }
    let context = crate::project_config::settings_load::load(root)?;
    prepared_references(&context)
}

fn prepared_references(context: &Context) -> Result<i32> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let guard = ReferenceGuard {
        context,
        repository: crate::system_access::vcs::Repository::new(&context.root),
        // DECISION: D285
        closed_base: catalog_run(&context.root)?.then_some(context.config.git.base.as_str()),
    };
    for line in input.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [old, new, reference] = fields.as_slice() else {
            return Ok(1);
        };
        let Some(branch) = branch_of(reference) else {
            continue;
        };
        if let Some(reason) = guard.refusal(&Update { branch, old, new })? {
            console::stderr(reason);
            return Ok(1);
        }
    }
    Ok(0)
}

fn branch_of(reference: &str) -> Option<&str> {
    let (area, branch) = reference.split_at_checked(HEADS.len())?;
    area.eq_ignore_ascii_case(HEADS).then_some(branch)
}

struct ReferenceGuard<'a> {
    context: &'a Context,
    repository: crate::system_access::vcs::Repository<'a>,
    closed_base: Option<&'a str>,
}

impl ReferenceGuard<'_> {
    fn refusal(&self, update: &Update<'_>) -> Result<Option<String>> {
        let settings = &self.context.config.git;
        let named = update.branch.to_lowercase();
        let closed = self.closed_base.filter(|base| named == base.to_lowercase());
        if let Some(base) = closed {
            return Ok(Some(format!("{base} changes only through feature-merge")));
        }
        let feature = named.starts_with(&settings.prefix.to_lowercase());
        let deletion = unset(update.new) && feature;
        if deletion {
            let merged = self.merged(update)?;
            return Ok(merged.then(|| "merged feature branches must be retained".to_owned()));
        }
        let faults = update.faults(self.context, &self.repository)?;
        let refused = !faults.is_empty();
        Ok(refused.then(|| faults.join("\n")))
    }

    fn merged(&self, deletion: &Update<'_>) -> Result<bool> {
        let unknown_tip = unset(deletion.old);
        let tip = if unknown_tip {
            self.repository.tip(deletion.branch)?
        } else {
            deletion.old.to_owned()
        };
        self.repository.ancestor(Revisions {
            from: &tip,
            to: &self.repository.tip(&self.context.config.git.base)?,
        })
    }
}
