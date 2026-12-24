use crate::project_memory::cards::{Shelf, parse};
use crate::settings_model::project_model::Key;
use anyhow::{Context as _, Result, bail};
use std::collections::BTreeSet;

const USAGE: &str = "ledger cards [archive] | card NAME | new TITLE | accept NAME | select NAME... | defer NAME | draft NAME | archive NAME | delete NAME | decision-number";

pub enum Request {
    List,
    Archived,
    Show(u32),
    DecisionNumber,
    New(String),
    Move(Transfer),
    Delete(u32),
}
pub struct Transfer {
    pub step: Step,
    pub cards: BTreeSet<u32>,
}
macro_rules! steps {
    ($($step:ident => $name:literal),+) => {
        #[derive(Clone, Copy)]
        pub enum Step {
            $($step),+
        }
        impl Step {
            const ALL: &'static [Self] = &[$(Self::$step),+];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$step => $name),+
                }
            }
        }
    };
}
steps!(Accept => "accept", Select => "select", Defer => "defer", Draft => "draft", Archive => "archive");
#[derive(Clone, Copy)]
pub enum Ledger {
    Changed,
    Unchanged,
}

impl Step {
    pub fn from(self) -> &'static [Shelf] {
        match self {
            Self::Accept => &[Shelf::Drafts],
            Self::Select | Self::Draft => &[Shelf::Backlog],
            Self::Defer => &[Shelf::Plan],
            Self::Archive => &[Shelf::Plan, Shelf::Drafts],
        }
    }
    pub fn to(self) -> Shelf {
        match self {
            Self::Accept | Self::Defer => Shelf::Backlog,
            Self::Select => Shelf::Plan,
            Self::Draft => Shelf::Drafts,
            Self::Archive => Shelf::Archive,
        }
    }
}
impl Request {
    pub fn parse(key: &Key, args: &[String]) -> Result<Self> {
        let (verb, rest) = args.split_first().context(USAGE)?;
        let step = Step::ALL.iter().copied().find(|step| step.name() == verb);
        if let Some(step) = step {
            return transfer(key, step, rest);
        }
        match (verb.as_str(), rest) {
            ("cards", []) => Ok(Self::List),
            ("cards", [shelf]) if shelf == "archive" => Ok(Self::Archived),
            ("card", [name]) => Ok(Self::Show(card(key, name)?)),
            ("decision-number", []) => Ok(Self::DecisionNumber),
            ("new", [title]) => Ok(Self::New(title.clone())),
            ("delete", [name]) => Ok(Self::Delete(card(key, name)?)),
            _ => bail!(USAGE),
        }
    }
    pub fn ledger(&self) -> Ledger {
        match self {
            Self::List | Self::Archived | Self::Show(_) | Self::DecisionNumber => Ledger::Unchanged,
            Self::New(_) | Self::Move(_) | Self::Delete(_) => Ledger::Changed,
        }
    }
}
fn transfer(key: &Key, step: Step, names: &[String]) -> Result<Request> {
    let cards = names
        .iter()
        .map(|name| card(key, name))
        .collect::<Result<BTreeSet<_>>>()?;
    let several = match step {
        Step::Select => !cards.is_empty(),
        Step::Accept | Step::Defer | Step::Draft | Step::Archive => cards.len() == 1,
    };
    if several {
        Ok(Request::Move(Transfer { step, cards }))
    } else {
        bail!(USAGE)
    }
}
fn card(key: &Key, name: &str) -> Result<u32> {
    parse(key, name).with_context(|| format!("{name} is not a card name {key}-NNN"))
}
