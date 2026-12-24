// DECISION: D213
use super::approved_changes::{Added, Review, Unsettled, Waiting};
use crate::command_runner::sandbox::catalog_run;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::vcs::Repository;
use anyhow::{Context as _, Result, ensure};

// DECISION: D250
pub enum Guarded {
    Exited(i32),
    Unapproved(String),
}
pub struct Approved {
    pending: Unsettled,
    committed: Unsettled,
}

pub fn approve(context: &Context, renew: fn(&Context) -> Result<()>) -> Result<i32> {
    let requested = catalog_run(&context.root)?;
    ensure!(
        !requested,
        "approve is the user's own confirmation and does not run inside a catalog command"
    );
    let repository = Repository::require(&context.root, "approve")?;
    let overlay = super::proposal::overlay(context)?;
    // DECISION: D266
    let alone = || Ok(Review::open(context, &repository)?.pending()?.nothing());
    if let Some(code) = super::proposal::run_operation(context, &overlay, alone)? {
        return Ok(code);
    }
    overlay.check()?;
    // DECISION: D218
    super::pin::install(context, &repository, &overlay)?;
    let applied = overlay.apply()?;
    let loaded = crate::project_config::settings_load::load(&context.root);
    let recorded = loaded
        .and_then(|reloaded| renew(&reloaded).map(|()| reloaded))
        .context("the proposal leaves the configuration invalid")
        .and_then(|reloaded| record(&reloaded, &repository));
    let approved = match recorded {
        Ok(approved) => approved,
        Err(error) => return Err(applied.undone(error)),
    };
    let names = applied.commit()?;
    let proposed = !names.is_empty();
    if proposed {
        console::stdout(format!("applied from the proposal: {}", names.join(", ")));
    }
    approved.report();
    Ok(0)
}

pub fn record(context: &Context, repository: &Repository<'_>) -> Result<Approved> {
    let review = Review::open(context, repository)?;
    let pending = review.pending()?;
    let committed = review.grant(&pending)?;
    Ok(Approved { pending, committed })
}

impl Approved {
    fn report(&self) {
        let none = self.pending.nothing() && self.committed.nothing();
        if none {
            console::stdout("no change of protected files and no new lint exception to approve");
        }
        reported(&self.pending, "stage and commit");
        reported(&self.committed, "already committed on this branch");
    }
}

fn reported(unsettled: &Unsettled, state: &str) {
    let Unsettled { files, exceptions } = unsettled;
    let changed = !files.is_empty();
    if changed {
        console::stdout(format!("approved; {state}: {}", names(files)));
    }
    if let Some(weakened) = weakened(files) {
        console::stdout(format!("approved with weakened settings:\n{weakened}"));
    }
    let excepted = !exceptions.is_empty();
    if excepted {
        console::stdout(format!(
            "approved new lint exceptions; {state}:\n{}",
            described(exceptions)
        ));
    }
}

pub(super) fn guard(context: &Context, repository: &Repository<'_>) -> Result<Option<String>> {
    let refused = Review::open(context, repository)?.staged()?;
    Ok(unapproved(&refused))
}

pub(super) fn settled(context: &Context, repository: &Repository<'_>) -> Result<()> {
    let current = crate::project_config::settings_load::load(&context.root)?;
    let refused = Review::open(&current, repository)?.branched()?;
    let Some(reasons) = unapproved(&refused) else {
        return Ok(());
    };
    anyhow::bail!(
        "the branch holds committed changes that wait for the user: {reasons}. Nothing was merged. Follow {}: show the user these changes, name each weakened setting and ask for `! just approve`, or undo them on the branch; then merge again",
        current.protection_skill()
    )
}

// DECISION: D250
fn unapproved(refused: &Unsettled) -> Option<String> {
    let Unsettled { files, exceptions } = refused;
    let accepted = refused.nothing();
    if accepted {
        return None;
    }
    let mut reasons = Vec::new();
    let changed = !files.is_empty();
    if changed {
        reasons.push(format!(
            "the user has not approved the content of the protected enforcement files {}, or an approved pin does not descend from the committed one; one approval covers one introduction of a content, and without approval lint settings may only add rules, lower thresholds, raise levels and remove exclusions or allowances",
            names(files)
        ));
    }
    if let Some(weakened) = weakened(files) {
        reasons.push(format!(
            "these settings are weakened, name each one when you ask for the approval:\n{weakened}\n"
        ));
    }
    // DECISION: D286
    let excepted = !exceptions.is_empty();
    if excepted {
        reasons.push(format!(
            "the user has not approved these new lint exceptions, each shown as file:line, decision, rule and the code it lifts:\n{}\n",
            described(exceptions)
        ));
    }
    Some(reasons.join("; "))
}

fn names(files: &[Waiting]) -> String {
    let paths: Vec<&str> = files
        .iter()
        .map(|waiting| waiting.changed.path.as_str())
        .collect();
    paths.join(", ")
}

fn weakened(files: &[Waiting]) -> Option<String> {
    let lines: Vec<String> = files.iter().filter_map(Waiting::weakening).collect();
    let weakens = !lines.is_empty();
    weakens.then(|| lines.join("\n"))
}

fn described(exceptions: &[Added]) -> String {
    let lines: Vec<String> = exceptions.iter().map(Added::describe).collect();
    lines.join("\n")
}
