use super::change::{Change, Relocation, Writing};
use super::links;
use super::numbering::next_card;
use super::open_queue::Queue;
use super::request::{Request, Transfer};
use crate::project_memory::cards::Shelf;
use anyhow::Result;

pub fn planned(queue: &Queue<'_>, request: &Request) -> Result<Change> {
    match request {
        Request::List | Request::Archived | Request::Show(_) | Request::DecisionNumber => {
            Ok(Change::default())
        }
        Request::New(title) => created(queue, title),
        Request::Move(transfer) => moved(queue, transfer),
        Request::Delete(number) => Ok(removed(queue, *number)),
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
        .filter(|card| card.shelf == transfer.step.from())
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
        removed: None,
    })
}
fn removed(queue: &Queue<'_>, number: u32) -> Change {
    let card = queue.cards.get(&number);
    let removed = card
        .filter(|card| !card.shelf.keeps_its_cards())
        .map(|card| card.shown.clone());
    Change {
        removed,
        ..Change::default()
    }
}
