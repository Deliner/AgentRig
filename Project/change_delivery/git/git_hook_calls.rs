use super::approval;
use super::approval::Guarded;
use super::state;
use crate::command_runner::sandbox::catalog_run;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::{Revisions, git_context as git};
use anyhow::Result;
use std::{
    io::{self, Read},
    path::Path,
};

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
    prepared_references(&context.root, &context.config.git)
}

fn prepared_references(
    root: &Path,
    settings: &crate::settings_model::project_model::Git,
) -> Result<i32> {
    let catalog = catalog_run(root)?;
    let base = format!("refs/heads/{}", settings.base).to_lowercase();
    let features = format!("refs/heads/{}", settings.prefix).to_lowercase();
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    for line in input.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [old, new, reference] = fields.as_slice() else {
            return Ok(1);
        };
        let named = reference.to_lowercase();
        // DECISION: D285
        let base_changed = catalog && named == base;
        if base_changed {
            console::stderr(format!(
                "{} changes only through feature-merge",
                settings.base
            ));
            return Ok(1);
        }
        let deletion = new.chars().all(|ch| ch == '0') && named.starts_with(&features);
        if deletion {
            let merged = Deletion { old, reference }.merged(root, &settings.base)?;
            if merged {
                console::stderr("merged feature branches must be retained");
                return Ok(1);
            }
        }
    }
    Ok(0)
}

struct Deletion<'a> {
    old: &'a str,
    reference: &'a str,
}

impl Deletion<'_> {
    fn merged(self, root: &Path, base: &str) -> Result<bool> {
        let unknown_tip = self.old.chars().all(|ch| ch == '0');
        let tip = if unknown_tip {
            let commit = format!("{reference}^{{commit}}", reference = self.reference);
            git(root, &["rev-parse", "--verify", &commit])?
        } else {
            self.old.to_owned()
        };
        let repository = crate::system_access::vcs::Repository::new(root);
        repository.ancestor(Revisions {
            from: &tip,
            to: &repository.tip(base)?,
        })
    }
}
