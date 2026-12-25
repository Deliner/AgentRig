// DECISION: D282
use super::card_text::{self, Layout, SCENARIOS};
use super::shelf::{ASSETS, CARD_DIRECTORIES, Card, RESULTS, STORED_MATERIALS, Shelf};
use super::shelf::{held, parse};
use crate::settings_model::project_model::Context;
use crate::settings_model::project_model::Key;
use crate::system_access::fs_with_context as fs;
use anyhow::{Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub struct Known {
    pub planned: BTreeSet<String>,
    pub archived: BTreeSet<String>,
    pub invariants: BTreeSet<String>,
}

pub fn check(context: &Context, memory: &Path, known: &Known) -> Result<()> {
    let key = &context.config.key;
    let cards = held(context, memory)?;
    let mut order = BTreeMap::new();
    for (number, card) in &cards {
        let text = titled(card, key)?;
        laid_out(card, key, &text, known)?;
        let after = card.prerequisites(key, &text)?;
        for (prior, line) in &after {
            ensure!(
                cards.contains_key(prior),
                "{}: After names {key}-{prior}, which is no card in {} (line {line})",
                card.shown.display(),
                CARD_DIRECTORIES.join(", ")
            );
        }
        order.insert(*number, after.into_keys().collect());
    }
    acyclic(key, &order)
}
fn titled(card: &Card, key: &Key) -> Result<String> {
    if card.directory {
        materials(card, &card.file_name(key))?;
    }
    let text = card.read(key)?;
    let heading = format!("# {key}-{} — ", card.number);
    let titled = text
        .lines()
        .next()
        .and_then(|line| line.strip_prefix(&heading))
        .is_some_and(|title| !title.trim().is_empty());
    ensure!(
        titled,
        "{}: the first line of a card is \"{heading}\" followed by its title (line 1)",
        card.shown.display()
    );
    Ok(text)
}
fn laid_out(card: &Card, key: &Key, text: &str, known: &Known) -> Result<()> {
    let file = card.shown_file(key);
    match card.shelf {
        Shelf::Drafts => {}
        Shelf::Backlog => ready(card, key, text, Shelf::Backlog)?,
        Shelf::Plan => {
            let entering = !holds(&known.planned, card, key);
            if entering {
                ready(card, key, text, Shelf::Plan)?;
            } else {
                current(card, text, &file)?;
            }
        }
        Shelf::Archive => {
            let prior_sections = card_text::prior(text, &file);
            if prior_sections {
                return Ok(());
            }
            let layout = current(card, text, &file)?;
            let entering = !holds(&known.archived, card, key);
            if entering {
                layout.bound(&known.invariants)?;
            }
        }
    }
    Ok(())
}
fn holds(names: &BTreeSet<String>, card: &Card, key: &Key) -> bool {
    let mut numbers = names
        .iter()
        .filter_map(|name| parse(key, name.trim_suffix(".md")));
    numbers.any(|number| number == card.number)
}
pub fn ready(card: &Card, key: &Key, text: &str, entered: Shelf) -> Result<()> {
    let file = card.shown_file(key);
    let layout = current(card, text, &file)?;
    let scenarios = if card.directory {
        fs::present(fs::read_to_string(card.entry.join(SCENARIOS)))?
    } else {
        None
    };
    let moved = scenarios
        .as_deref()
        .map(card_text::moved)
        .unwrap_or_default();
    layout.ready(&moved, entered.directory())
}
pub fn delivered(card: &Card, key: &Key, text: &str) -> Result<()> {
    ready(card, key, text, Shelf::Archive)?;
    let mut evidence = String::new();
    for name in card.files(RESULTS)? {
        let bytes = fs::read(card.entry.join(name))?;
        evidence.push_str(&String::from_utf8_lossy(&bytes));
        evidence.push('\n');
    }
    let file = card.shown_file(key);
    card_text::parse(text, &file)?.confirmed(&evidence)
}
pub fn bound(card: &Card, key: &Key, text: &str, invariants: &BTreeSet<String>) -> Result<()> {
    let file = card.shown_file(key);
    card_text::parse(text, &file)?.bound(invariants)
}
fn current<'a>(card: &Card, text: &'a str, file: &'a Path) -> Result<Layout<'a>> {
    let layout = card_text::parse(text, file)?;
    layout.names(&card.files(ASSETS)?)?;
    Ok(layout)
}
fn materials(card: &Card, name: &str) -> Result<()> {
    for entry in fs::read_dir(&card.entry)? {
        let found = entry?.file_name();
        let stored = STORED_MATERIALS.iter().any(|material| found == *material);
        let held = found == name || found == SCENARIOS || stored;
        ensure!(
            held,
            "{}: a card directory holds only {name}, assets/, results/ and scenarios.md",
            card.shown.join(found).display()
        );
    }
    Ok(())
}
fn acyclic(key: &Key, order: &BTreeMap<u32, BTreeSet<u32>>) -> Result<()> {
    let mut done = BTreeSet::new();
    while done.len() < order.len() {
        let before = done.len();
        for (number, after) in order {
            let ready = after.iter().all(|prior| done.contains(prior));
            if ready {
                done.insert(*number);
            }
        }
        let progressed = done.len() > before;
        ensure!(
            progressed,
            "After forms a cycle that leaves {} waiting",
            waiting(key, order, &done)
        );
    }
    Ok(())
}
fn waiting(key: &Key, order: &BTreeMap<u32, BTreeSet<u32>>, done: &BTreeSet<u32>) -> String {
    let waiting = order.keys().filter(|number| !done.contains(*number));
    let names: Vec<String> = waiting.map(|number| format!("{key}-{number}")).collect();
    names.join(", ")
}
