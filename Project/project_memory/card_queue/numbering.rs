use super::open_queue::Queue;
use crate::project_memory::cards::{Shelf, branches, carried_card, parse};
use crate::system_access::vcs::Repository;
use anyhow::{Context as _, Result};
use std::path::Path;

pub(super) fn next_card(queue: &Queue<'_>) -> Result<u32> {
    let held = queue.cards.keys().next_back().copied();
    let last = held.max(recorded(queue)?).unwrap_or_default();
    last.checked_add(1).context("card numbers are exhausted")
}
fn recorded(queue: &Queue<'_>) -> Result<Option<u32>> {
    let Some(repository) = Repository::discover(&queue.context.root)? else {
        return Ok(None);
    };
    let sections = Shelf::ALL.iter();
    let shelves: Vec<String> = sections
        .map(|&shelf| queue.directory(shelf).display().to_string())
        .collect();
    let mut args = vec!["log", "--all", "--pretty=format:", "--name-only", "--"];
    args.extend(shelves.iter().map(String::as_str));
    let names = String::from_utf8(repository.run(&args)?)?;
    let memory = queue.shown_memory();
    let (context, key) = (queue.context, &queue.context.config.key);
    let numbers = names.lines().filter_map(|name| {
        let inside = Path::new(name).strip_prefix(memory).ok()?;
        let entry = inside.components().nth(1)?.as_os_str().to_str()?;
        parse(key, entry.trim_suffix(".md"))
    });
    let branches = branches(context, &repository)?;
    let carried = branches
        .iter()
        .filter_map(|branch| parse(key, &carried_card(context, branch)?));
    Ok(numbers.chain(carried).max())
}
