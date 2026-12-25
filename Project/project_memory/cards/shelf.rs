// DECISION: D282
use crate::project_memory::documents::number;
use crate::settings_model::project_model::Context;
use crate::settings_model::project_model::Key;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result, bail};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub const CARD_DIRECTORIES: [&str; 4] = [DRAFTS, BACKLOG, PLAN, ARCHIVE];
const DRAFTS: &str = "Drafts";
pub const BACKLOG: &str = "Backlog";
pub const PLAN: &str = "Plan";
pub const ARCHIVE: &str = "Archive";
pub(super) const ASSETS: &str = "assets";
pub(super) const RESULTS: &str = "results";
pub const STORED_MATERIALS: [&str; 2] = [ASSETS, RESULTS];
const PREREQUISITES: &str = "After: ";
const REGISTRIES: [&str; 4] = ["Plan.md", "Plan", "Backlog.md", "Backlog"];

macro_rules! shelves {
    ($($shelf:ident => $directory:ident),+) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub enum Shelf {
            $($shelf),+
        }
        impl Shelf {
            pub const ALL: &'static [Self] = &[$(Self::$shelf),+];

            pub fn directory(self) -> &'static str {
                match self {
                    $(Self::$shelf => $directory),+
                }
            }
        }
    };
}
shelves!(Drafts => DRAFTS, Backlog => BACKLOG, Plan => PLAN, Archive => ARCHIVE);
pub struct Card {
    pub entry: PathBuf,
    pub shown: PathBuf,
    pub directory: bool,
    pub shelf: Shelf,
    pub number: u32,
}
struct Found {
    entry: PathBuf,
    shelf: Shelf,
}

impl Shelf {
    pub fn keeps_its_cards(self) -> bool {
        match self {
            Self::Archive => true,
            Self::Drafts | Self::Backlog | Self::Plan => false,
        }
    }
    fn registries(self) -> &'static [&'static str] {
        match self {
            Self::Archive => &REGISTRIES,
            Self::Drafts | Self::Backlog | Self::Plan => &[],
        }
    }
}

pub fn held(context: &Context, memory: &Path) -> Result<BTreeMap<u32, Card>> {
    let key = &context.config.key;
    let mut entries = Vec::new();
    for &shelf in Shelf::ALL {
        entries.extend(shelved(memory, shelf)?);
    }
    entries.sort_by(|found, other| found.entry.cmp(&other.entry));
    let mut cards: BTreeMap<u32, Card> = BTreeMap::new();
    for found in entries {
        let card = Card::at(context, found)?;
        if let Some(prior) = cards.get(&card.number) {
            bail!(
                "{key}-{} lies in both {} and {}",
                card.number,
                prior.shown.display(),
                card.shown.display()
            );
        }
        cards.insert(card.number, card);
    }
    Ok(cards)
}
fn shelved(memory: &Path, shelf: Shelf) -> Result<Vec<Found>> {
    let directory = memory.join(shelf.directory());
    let Some(entries) = fs::present(fs::read_dir(&directory))? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?.path();
        let registry = shelf.registries().iter().any(|name| entry.ends_with(name));
        if registry {
            continue;
        }
        found.push(Found { entry, shelf });
    }
    Ok(found)
}
impl Card {
    fn at(context: &Context, found: Found) -> Result<Self> {
        let Found { entry, shelf } = found;
        let key = &context.config.key;
        let shown = entry.trim_prefix(&context.root).to_path_buf();
        let directory = fs::metadata(&entry)?.is_dir();
        let name = entry
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let stem = if directory {
            Some(name)
        } else {
            name.strip_suffix(".md")
        };
        let number = stem.and_then(|stem| parse(key, stem)).with_context(|| {
            let hint = suggested(name);
            format!(
                "{}: a card is named {key}-{hint}.md or {key}-{hint}/",
                shown.display()
            )
        })?;
        Ok(Self {
            entry,
            shown,
            directory,
            shelf,
            number,
        })
    }
    pub fn file_name(&self, key: &Key) -> String {
        format!("{key}-{}.md", self.number)
    }
    pub fn file(&self, key: &Key) -> PathBuf {
        self.inside(&self.entry, key)
    }
    pub fn shown_file(&self, key: &Key) -> PathBuf {
        self.inside(&self.shown, key)
    }
    fn inside(&self, entry: &Path, key: &Key) -> PathBuf {
        if self.directory {
            entry.join(self.file_name(key))
        } else {
            entry.to_path_buf()
        }
    }
    pub fn read(&self, key: &Key) -> Result<String> {
        let Some(text) = fs::present(fs::read_to_string(self.file(key)))? else {
            bail!(
                "{}: a card directory holds its card {}",
                self.shown.display(),
                self.file_name(key)
            );
        };
        Ok(text)
    }
    pub fn prerequisites(&self, key: &Key, text: &str) -> Result<BTreeMap<u32, usize>> {
        let preamble = text.lines().take_while(|line| !line.starts_with("## "));
        let mut after = BTreeMap::new();
        for (index, line) in preamble.enumerate() {
            let Some(names) = line.strip_prefix(PREREQUISITES) else {
                continue;
            };
            let place = index.saturating_add(1);
            for name in names.split(',').map(str::trim) {
                let prior = parse(key, name).with_context(|| {
                    let shown = self.shown.display();
                    format!(
                        "{shown}: After names {name}, which is not a card name {key}-NNN (line {place})"
                    )
                })?;
                after.insert(prior, place);
            }
        }
        Ok(after)
    }
    pub fn files(&self, start: &str) -> Result<Vec<String>> {
        let mut pending = if self.directory {
            vec![self.entry.join(start)]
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
}
pub fn parse(key: &Key, name: &str) -> Option<u32> {
    number(name.strip_prefix(&format!("{key}-"))?)
}
fn suggested(name: &str) -> String {
    let digits: String = name.chars().filter(char::is_ascii_digit).collect();
    let number: Option<u32> = digits.parse().ok();
    number.map_or_else(|| "NNN".into(), |number| number.to_string())
}
