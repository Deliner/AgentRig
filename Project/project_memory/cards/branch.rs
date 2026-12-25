// DECISION: D282
use super::shelf::Shelf;
use crate::project_memory::documents::number;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::Repository;
use anyhow::{Result, bail, ensure};
use std::path::PathBuf;

struct Place {
    shelf: Shelf,
    path: PathBuf,
}

pub fn active_card(context: &Context) -> Result<Option<PathBuf>> {
    let Some(repository) = Repository::discover(&context.root)? else {
        return Ok(None);
    };
    card_of(context, &repository.observe()?.branch)
}
pub fn card_of(context: &Context, branch: &str) -> Result<Option<PathBuf>> {
    let Some(card) = carried_card(context, branch) else {
        return Ok(None);
    };
    Ok(placed(context, &card)?.map(|place| place.path))
}
fn placed(context: &Context, card: &str) -> Result<Option<Place>> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    for &shelf in Shelf::ALL {
        let directory = memory.join(shelf.directory());
        for path in [directory.join(format!("{card}.md")), directory.join(card)] {
            let held = fs::try_exists(&path)?;
            if held {
                return Ok(Some(Place { shelf, path }));
            }
        }
    }
    Ok(None)
}
pub fn admit_branch(context: &Context, repository: &Repository, name: &str) -> Result<()> {
    let key = &context.config.key;
    let numbered = name
        .strip_prefix(&format!("{key}-"))
        .filter(|rest| rest.starts_with(|first: char| first.is_ascii_digit()));
    let Some(numbered) = numbered else {
        bail!(
            "{name} names no card, and a branch is made only for one: create it with `just ledger new \"title\"` and name the branch after its number, such as {key}-207-queue-key"
        );
    };
    let mut parts = numbered.split('-');
    let number = parts.next().and_then(number);
    let worded = parts.all(|word| !word.is_empty() && word.chars().all(char::is_alphanumeric));
    let Some(number) = number.filter(|_| worded) else {
        bail!(
            "{name} is no branch name: it is the card and words of letters and digits, all joined by hyphens, such as {key}-207-queue-key"
        );
    };
    let card = format!("{key}-{number}");
    let Some(place) = placed(context, &card)? else {
        bail!("there is no card {card}");
    };
    ensure!(
        !place.shelf.keeps_its_cards(),
        "{card} is delivered and lies in {}/; further work needs a new card, `just ledger new \"title\"`",
        place.shelf.directory()
    );
    if let Some(branch) = branch_of(context, repository, &card)? {
        bail!(
            "{card} already has the branch {branch}, which exists here or on the configured remote; continue on it: `just write -- git switch {branch}`"
        );
    }
    Ok(())
}
fn branch_of(context: &Context, repository: &Repository, card: &str) -> Result<Option<String>> {
    let remote = context.config.git.remote.iter();
    let remote = remote.map(|remote| format!("refs/remotes/{remote}/"));
    for place in std::iter::once("refs/heads/".to_owned()).chain(remote) {
        let listed = repository.run(&["for-each-ref", "--format=%(refname)", &place])?;
        let listed = String::from_utf8(listed)?;
        let mut branches = listed.lines().filter_map(|name| name.strip_prefix(&place));
        let carrying = |branch: &&str| carried_card(context, branch).as_deref() == Some(card);
        if let Some(branch) = branches.find(carrying) {
            return Ok(Some(branch.to_owned()));
        }
    }
    Ok(None)
}
pub fn carried_card(context: &Context, branch: &str) -> Option<String> {
    let key = &context.config.key;
    let name = branch.strip_prefix(context.config.git.prefix.as_str())?;
    let numbered = name.strip_prefix(&format!("{key}-"))?;
    let digits = numbered
        .split_once('-')
        .map_or(numbered, |(digits, _)| digits);
    number(digits).map(|number| format!("{key}-{number}"))
}
