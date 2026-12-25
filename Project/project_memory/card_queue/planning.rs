use super::change::{Change, Relocation, Writing};
use super::links;
use super::numbering::next_card;
use super::open_queue::Queue;
use super::request::{Request, Transfer};
use crate::project_memory::cards::{Shelf, scratch_of};
use anyhow::Result;
use std::path::PathBuf;

pub(super) fn planned(queue: &Queue<'_>, request: &Request) -> Result<Change> {
    match request {
        Request::List | Request::Archived | Request::Show(_) | Request::DecisionNumber => {
            Ok(Change::default())
        }
        Request::New(title) => created(queue, title),
        Request::Move(transfer) => moved(queue, transfer),
        Request::Delete(number) => removed(queue, *number),
    }
}
fn created(queue: &Queue<'_>, title: &str) -> Result<Change> {
    let number = next_card(queue)?;
    let name = queue.name(number);
    let path = queue.directory(Shelf::Drafts).join(format!("{name}.md"));
    let text = format!("# {name} — {}\n", title.trim());
    Ok(Change {
        writes: vec![Writing { path, text }],
        ..Change::default()
    })
}
fn moved(queue: &Queue<'_>, transfer: &Transfer) -> Result<Change> {
    let destination = queue.directory(transfer.step.to());
    let named = transfer
        .cards
        .iter()
        .filter_map(|number| queue.cards.get(number));
    let moves: Vec<Relocation> = named
        .filter(|card| transfer.step.from().contains(&card.shelf))
        .filter_map(|card| {
            let name = card.shown.file_name()?;
            Some(Relocation {
                from: card.shown.clone(),
                to: destination.join(name),
            })
        })
        .collect();
    Ok(Change {
        writes: links::rewritten(queue, &moves)?,
        moves,
        ..Change::default()
    })
}
fn removed(queue: &Queue<'_>, number: u32) -> Result<Change> {
    let card = queue.cards.get(&number);
    let Some(card) = card.filter(|card| !card.shelf.keeps_its_cards()) else {
        return Ok(Change::default());
    };
    let scratch = scratch_of(queue.context, &queue.name(number))?;
    let removed: Vec<PathBuf> = scratch.into_iter().chain([card.shown.clone()]).collect();
    Ok(Change {
        removed,
        ..Change::default()
    })
}
