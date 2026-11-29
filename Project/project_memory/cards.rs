// DECISION: D012
// DECISION: D031
// DECISION: D242
// DECISION: D245
use super::card_text::{self, Layout, SCENARIOS};
use super::format::number;
use crate::project_config::{Context, Key};
use crate::shared::fs_with_context as fs;
use crate::shared::vcs::Repository;
use anyhow::{Context as _, Result, bail, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub const CARD_DIRECTORIES: [&str; 3] = [BACKLOG, PLAN, ARCHIVE];
pub const BACKLOG: &str = "Backlog";
pub const PLAN: &str = "Plan";
pub const ARCHIVE: &str = "Archive";
pub const STORED_MATERIALS: [&str; 2] = [ASSETS, "results"];
const ASSETS: &str = "assets";
const PREREQUISITES: &str = "After: ";
const REGISTRIES: [&str; 4] = ["Plan.md", "Plan", "Backlog.md", "Backlog"];

#[derive(Clone, Copy)]
enum Shelf {
    Backlog,
    Plan,
    Archive,
}
struct Card {
    entry: PathBuf,
    shown: PathBuf,
    directory: bool,
    shelf: Shelf,
}

pub fn check(context: &Context, memory: &Path, planned: &BTreeSet<String>) -> Result<()> {
    let key = &context.config.key;
    let planned: BTreeSet<u32> = planned
        .iter()
        .filter_map(|name| parse(key, name.trim_suffix(".md")))
        .collect();
    let cards = numbered(key, entries(context, memory)?)?;
    let mut order = BTreeMap::new();
    for (number, card) in &cards {
        let text = card.text(key, *number, &planned)?;
        let after = card.prerequisites(key, &text)?;
        for prior in &after {
            ensure!(
                cards.contains_key(prior),
                "{}: After names {key}-{prior}, which is no card in {}",
                card.shown.display(),
                CARD_DIRECTORIES.join(", ")
            );
        }
        order.insert(*number, after);
    }
    acyclic(key, &order)
}
pub fn active_card(context: &Context) -> Result<Option<PathBuf>> {
    let Some(repository) = Repository::discover(&context.root)? else {
        return Ok(None);
    };
    card_of(context, &repository.observe()?.branch)
}
pub fn card_of(context: &Context, branch: &str) -> Result<Option<PathBuf>> {
    let memory = context.path(&context.config.paths.memory)?;
    let Some(card) = carried(context, branch) else {
        return Ok(None);
    };
    let places = CARD_DIRECTORIES.map(|directory| memory.join(directory));
    let forms = places
        .iter()
        .flat_map(|place| [place.join(format!("{card}.md")), place.join(&card)]);
    for path in forms {
        let held = fs::try_exists(&path)?;
        if held {
            return Ok(Some(path));
        }
    }
    Ok(None)
}
pub fn planned_cards(context: &Context) -> Result<Vec<String>> {
    let memory = context.path(&context.config.paths.memory)?;
    let key = &context.config.key;
    let mut numbers = BTreeSet::new();
    for card in shelved(context, &memory, Shelf::Plan)? {
        numbers.insert(card.number(key)?);
    }
    Ok(numbers
        .iter()
        .map(|number| format!("{key}-{number}"))
        .collect())
}
fn carried(context: &Context, branch: &str) -> Option<String> {
    let key = &context.config.key;
    let name = branch.strip_prefix(context.config.git.prefix.as_str())?;
    let numbered = name.strip_prefix(&format!("{key}-"))?;
    let digits = numbered
        .split_once('-')
        .map_or(numbered, |(digits, _)| digits);
    number(digits).map(|number| format!("{key}-{number}"))
}
fn entries(context: &Context, memory: &Path) -> Result<Vec<Card>> {
    let mut found = shelved(context, memory, Shelf::Backlog)?;
    found.extend(shelved(context, memory, Shelf::Plan)?);
    found.extend(shelved(context, memory, Shelf::Archive)?);
    found.sort_by(|card, other| card.entry.cmp(&other.entry));
    Ok(found)
}
fn shelved(context: &Context, memory: &Path, shelf: Shelf) -> Result<Vec<Card>> {
    let registries = shelf.registries();
    let listed = listed(&memory.join(shelf.directory()))?;
    let cards = listed
        .into_iter()
        .filter(|path| !registries.iter().any(|name| path.ends_with(name)));
    cards
        .map(|entry| Card::at(&context.root, entry, shelf))
        .collect()
}
fn listed(directory: &Path) -> Result<Vec<PathBuf>> {
    let Some(entries) = fs::present(fs::read_dir(directory))? else {
        return Ok(Vec::new());
    };
    entries.map(|entry| Ok(entry?.path())).collect()
}
fn numbered(key: &Key, entries: Vec<Card>) -> Result<BTreeMap<u32, Card>> {
    let mut cards: BTreeMap<u32, Card> = BTreeMap::new();
    for card in entries {
        let number = card.number(key)?;
        if let Some(prior) = cards.get(&number) {
            bail!(
                "{key}-{number} lies in both {} and {}",
                prior.shown.display(),
                card.shown.display()
            );
        }
        cards.insert(number, card);
    }
    Ok(cards)
}
impl Shelf {
    fn directory(self) -> &'static str {
        match self {
            Self::Backlog => BACKLOG,
            Self::Plan => PLAN,
            Self::Archive => ARCHIVE,
        }
    }
    fn registries(self) -> &'static [&'static str] {
        match self {
            Self::Archive => &REGISTRIES,
            Self::Backlog | Self::Plan => &[],
        }
    }
}
impl Card {
    fn at(root: &Path, entry: PathBuf, shelf: Shelf) -> Result<Self> {
        let shown = entry.trim_prefix(root).to_path_buf();
        let directory = fs::metadata(&entry)?.is_dir();
        Ok(Self {
            entry,
            shown,
            directory,
            shelf,
        })
    }
    fn number(&self, key: &Key) -> Result<u32> {
        let name = self
            .entry
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let stem = if self.directory {
            Some(name)
        } else {
            name.strip_suffix(".md")
        };
        stem.and_then(|stem| parse(key, stem)).with_context(|| {
            let hint = suggested(name);
            format!(
                "{}: a card is named {key}-{hint}.md or {key}-{hint}/",
                self.shown.display()
            )
        })
    }
    fn prerequisites(&self, key: &Key, text: &str) -> Result<BTreeSet<u32>> {
        let preamble = text.lines().take_while(|line| !line.starts_with("## "));
        let mut after = BTreeSet::new();
        for names in preamble.filter_map(|line| line.strip_prefix(PREREQUISITES)) {
            for name in names.split(',').map(str::trim) {
                let prior = parse(key, name).with_context(|| {
                    let shown = self.shown.display();
                    format!("{shown}: After names {name}, which is not a card name {key}-NNN")
                })?;
                after.insert(prior);
            }
        }
        Ok(after)
    }
    fn text(&self, key: &Key, number: u32, planned: &BTreeSet<u32>) -> Result<String> {
        let card = format!("{key}-{number}.md");
        let shown = self.shown.display();
        let (path, file) = if self.directory {
            self.materials(&card)?;
            (self.entry.join(&card), self.shown.join(&card))
        } else {
            (self.entry.clone(), self.shown.clone())
        };
        let Some(text) = fs::present(fs::read_to_string(&path))? else {
            bail!("{shown}: a card directory holds its card {card}");
        };
        let heading = format!("# {key}-{number} — ");
        let titled = text
            .lines()
            .next()
            .and_then(|line| line.strip_prefix(&heading))
            .is_some_and(|title| !title.trim().is_empty());
        ensure!(
            titled,
            "{shown}: the first line of a card is \"{heading}\" followed by its title"
        );
        self.laid_out(&text, &file, number, planned)?;
        Ok(text)
    }
    fn laid_out(
        &self,
        text: &str,
        file: &Path,
        number: u32,
        planned: &BTreeSet<u32>,
    ) -> Result<()> {
        match self.shelf {
            Shelf::Backlog => {
                self.current(text, file)?;
            }
            Shelf::Plan => {
                let layout = self.current(text, file)?;
                let entering = !planned.contains(&number);
                if entering {
                    layout.ready(&self.moved()?, PLAN)?;
                }
            }
            Shelf::Archive => {
                let prior_sections = card_text::prior(text, file);
                if prior_sections {
                    return Ok(());
                }
                self.current(text, file)?;
            }
        }
        Ok(())
    }
    fn current<'a>(&self, text: &'a str, file: &'a Path) -> Result<Layout<'a>> {
        let layout = card_text::parse(text, file)?;
        layout.names(&self.assets()?)?;
        Ok(layout)
    }
    fn materials(&self, card: &str) -> Result<()> {
        for entry in fs::read_dir(&self.entry)? {
            let name = entry?.file_name();
            let stored = STORED_MATERIALS.iter().any(|material| name == *material);
            let held = name == card || name == SCENARIOS || stored;
            ensure!(
                held,
                "{}: a card directory holds only {card}, assets/, results/ and scenarios.md",
                self.shown.join(name).display()
            );
        }
        Ok(())
    }
    fn assets(&self) -> Result<Vec<String>> {
        let start = self.entry.join(ASSETS);
        let mut pending = if self.directory {
            vec![start]
        } else {
            Vec::new()
        };
        let mut found = Vec::new();
        while let Some(directory) = pending.pop() {
            let Some(entries) = fs::present(fs::read_dir(&directory))? else {
                continue;
            };
            for entry in entries {
                let entry = entry?;
                let path = entry.path();
                let nested = entry.file_type()?.is_dir();
                if nested {
                    pending.push(path);
                } else {
                    found.push(path.trim_prefix(&self.entry).display().to_string());
                }
            }
        }
        found.sort();
        Ok(found)
    }
    fn moved(&self) -> Result<BTreeMap<u32, usize>> {
        let scenarios = if self.directory {
            fs::present(fs::read_to_string(self.entry.join(SCENARIOS)))?
        } else {
            None
        };
        Ok(scenarios
            .as_deref()
            .map(card_text::moved)
            .unwrap_or_default())
    }
}
fn parse(key: &Key, name: &str) -> Option<u32> {
    number(name.strip_prefix(&format!("{key}-"))?)
}
fn suggested(name: &str) -> String {
    let digits: String = name.chars().filter(char::is_ascii_digit).collect();
    let number: Option<u32> = digits.parse().ok();
    number.map_or_else(|| "NNN".into(), |number| number.to_string())
}
// DECISION: D127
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
