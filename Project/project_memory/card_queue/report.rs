use super::change::Change;
use super::open_queue::Queue;
use super::request::{Request, Step, Transfer};
use crate::project_memory::cards::{Card, Shelf};
use crate::project_memory::registry::next_decision;
use anyhow::Result;

const EMPTY: &str = "  (empty)";

pub(super) fn reported(queue: &Queue<'_>, request: &Request, change: &Change) -> Result<String> {
    match request {
        Request::List => overview(queue),
        Request::Archived => listed(queue, Shelf::Archive),
        Request::Show(number) => shown(queue, *number),
        Request::DecisionNumber => next_decision(&queue.memory),
        Request::New(_) => Ok(paths(change)),
        Request::Move(transfer) => moved(queue, transfer, change),
        Request::Delete(_) => Ok(format!("deleted {}", paths(change))),
    }
}
fn paths(change: &Change) -> String {
    let shown: Vec<String> = change
        .paths()
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    shown.join("\n")
}
fn overview(queue: &Queue<'_>) -> Result<String> {
    let mut sections = Vec::new();
    for shelf in [Shelf::Drafts, Shelf::Backlog, Shelf::Plan] {
        sections.push(listed(queue, shelf)?);
    }
    let archived = held(queue, Shelf::Archive).count();
    sections.push(format!("{}: {archived}", Shelf::Archive.directory()));
    Ok(sections.join("\n"))
}
fn held<'a>(queue: &'a Queue<'_>, shelf: Shelf) -> impl Iterator<Item = &'a Card> {
    queue.cards.values().filter(move |card| card.shelf == shelf)
}
fn listed(queue: &Queue<'_>, shelf: Shelf) -> Result<String> {
    let key = &queue.context.config.key;
    let mut lines = vec![format!("{}:", shelf.directory())];
    for card in held(queue, shelf) {
        let text = card.read(key)?;
        let heading = text.lines().next().unwrap_or_default();
        lines.push(format!("  {}", heading.trim_prefix("# ")));
    }
    let empty = lines.len() == 1;
    if empty {
        lines.push(EMPTY.to_owned());
    }
    Ok(lines.join("\n"))
}
fn shown(queue: &Queue<'_>, number: u32) -> Result<String> {
    let key = &queue.context.config.key;
    let card = queue.card(number)?;
    let file = card.shown_file(key);
    let own = card.file_name(key);
    let mut lines = vec![
        card.read(key)?.trim_end().to_owned(),
        String::new(),
        format!("Section: {}", card.shelf.directory()),
        format!("File: {}", file.display()),
    ];
    let others = card.files("")?.into_iter().filter(|name| *name != own);
    lines.extend(others.map(|name| format!("Also: {}", card.shown.join(name).display())));
    Ok(lines.join("\n"))
}
fn moved(queue: &Queue<'_>, transfer: &Transfer, change: &Change) -> Result<String> {
    let mut lines: Vec<String> = change
        .moves
        .iter()
        .map(|moved| {
            let from = moved.from.display();
            let to = moved.to.display();
            format!("{from} -> {to}")
        })
        .collect();
    match transfer.step {
        Step::Defer => lines.extend(waiting(queue, transfer)?),
        Step::Accept | Step::Select | Step::Draft | Step::Archive => {}
    }
    Ok(lines.join("\n"))
}
fn waiting(queue: &Queue<'_>, transfer: &Transfer) -> Result<Vec<String>> {
    let key = &queue.context.config.key;
    let mut found = Vec::new();
    for (number, card) in &queue.cards {
        let after = card.prerequisites(key, &card.read(key)?)?;
        let waits = transfer.cards.iter().any(|prior| after.contains_key(prior));
        if waits {
            found.push(format!("{} waits for it by After", queue.name(*number)));
        }
    }
    Ok(found)
}
