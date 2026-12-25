use super::links;
use super::open_queue::Queue;
use super::request::{Request, Step, Transfer};
use crate::project_memory::cards::{Card, Shelf, bound, delivered, ready};
use crate::project_memory::registry::invariants;
use anyhow::{Result, ensure};

pub(super) fn refuse(queue: &Queue<'_>, request: &Request) -> Result<()> {
    match request {
        Request::List | Request::Archived | Request::Show(_) | Request::DecisionNumber => Ok(()),
        Request::New(title) => titled(title),
        Request::Move(transfer) => movable(queue, transfer),
        Request::Delete(number) => deletable(queue, *number),
    }
}
fn titled(title: &str) -> Result<()> {
    let named = !title.trim().is_empty() && !title.contains('\n');
    ensure!(named, "a card needs a title of one line");
    Ok(())
}
fn movable(queue: &Queue<'_>, transfer: &Transfer) -> Result<()> {
    let step = transfer.step;
    for number in &transfer.cards {
        let card = queue.card(*number)?;
        let placed = step.from().contains(&card.shelf);
        let left: Vec<String> = step
            .from()
            .iter()
            .map(|shelf| format!("{}/", shelf.directory()))
            .collect();
        ensure!(
            placed,
            "{} lies in {}/; `ledger {}` moves a card from {} to {}/",
            queue.name(*number),
            card.shelf.directory(),
            step.name(),
            left.join(" or "),
            step.to().directory()
        );
        entering(queue, card, step)?;
    }
    Ok(())
}
fn entering(queue: &Queue<'_>, card: &Card, step: Step) -> Result<()> {
    let key = &queue.context.config.key;
    match step {
        Step::Accept | Step::Select => ready(card, key, &card.read(key)?, step.to()),
        Step::Archive => {
            let text = card.read(key)?;
            match card.shelf {
                Shelf::Drafts => delivered(card, key, &text)?,
                Shelf::Backlog | Shelf::Plan | Shelf::Archive => {}
            }
            bound(card, key, &text, &invariants(&queue.memory)?)
        }
        Step::Defer | Step::Draft => Ok(()),
    }
}
fn deletable(queue: &Queue<'_>, number: u32) -> Result<()> {
    let card = queue.card(number)?;
    let name = queue.name(number);
    let kept = card.shelf.keeps_its_cards();
    ensure!(
        !kept,
        "{name} lies in Archive/; a delivered card is not deleted"
    );
    let mut places = links::pointing(queue, &card.shown)?;
    let key = &queue.context.config.key;
    for (other, waiting) in &queue.cards {
        let own = *other == number;
        if own {
            continue;
        }
        let after = waiting.prerequisites(key, &waiting.read(key)?)?;
        if let Some(line) = after.get(&number) {
            places.push(format!("{}:{line}", waiting.shown_file(key).display()));
        }
    }
    let unnamed = places.is_empty();
    ensure!(unnamed, "{name} is still named at {}", places.join(", "));
    Ok(())
}
