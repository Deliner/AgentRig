use super::name_answer::{Answer, Found, Located, Meaning, Meanings};
use super::name_query::{Kind, Skipped};
use crate::structural_lint::architecture::extraction::{Access, PathEnd, RustImport};
use anyhow::{Result, ensure};
use std::{collections::HashMap, slice};

// DECISION: D136
pub(super) struct UseLine<'a> {
    pub(super) import: &'a RustImport,
    pub(super) module: Vec<String>,
    pub(super) brings: Meanings,
    pub(super) index: usize,
}

impl UseLine<'_> {
    fn meaning(&self, kind: Kind) -> &Meaning {
        match kind {
            Kind::Container => &self.brings.container,
            Kind::Value => &self.brings.value,
        }
    }

    pub(super) fn itself(&self, skipped: Skipped) -> bool {
        match skipped {
            Skipped::Nothing => false,
            Skipped::Line(index) | Skipped::Waiting(index) => index == self.index,
        }
    }

    pub(super) fn answer(&self, kind: Kind, skipped: Skipped) -> Answer {
        let itself = self.itself(skipped);
        if itself {
            return Answer::Absent;
        }
        let answer = &self.meaning(kind).answer;
        match (answer, skipped) {
            (Answer::Waiting, Skipped::Waiting(_)) => self.given_up(),
            (Answer::Found(_) | Answer::Waiting | Answer::Unresolved(_) | Answer::Absent, _) => {
                answer.clone().map(Found::imported)
            }
        }
    }

    pub(super) fn supposes(&self, kind: Kind) -> bool {
        match (self.import.end, kind) {
            (PathEnd::Module | PathEnd::Import, Kind::Container) | (PathEnd::Name, Kind::Value) => {
                true
            }
            (PathEnd::Module | PathEnd::Import, Kind::Value) | (PathEnd::Name, Kind::Container) => {
                false
            }
        }
    }

    pub(super) fn guess(&self, kind: Kind, skipped: Skipped) -> Option<Found> {
        let itself = self.itself(skipped);
        if itself {
            return None;
        }
        self.meaning(kind).guess.clone()
    }

    pub(super) fn carried(&self, found: Found) -> Found {
        let closed = self.import.access.private();
        let within = closed.then(|| self.module.clone()).or(found.within);
        Found { within, ..found }
    }

    pub(super) fn leads_to(&self, module: &[String]) -> bool {
        match &self.brings.container.answer {
            Answer::Found(source) => match &source.place {
                Located::Module(source) => source == module,
                Located::Item(_) | Located::External(_) => false,
            },
            Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => false,
        }
    }

    pub(super) fn leads_around(&self, module: &[String]) -> bool {
        match &self.brings.container.answer {
            Answer::Found(source) => match &source.place {
                Located::Module(source) => module.starts_with(source),
                Located::Item(_) | Located::External(_) => false,
            },
            Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => false,
        }
    }

    fn given_up(&self) -> Answer {
        let answers = [&self.brings.container.answer, &self.brings.value.answer];
        let satisfied = answers.into_iter().any(Answer::known);
        let wildcard = self.import.name == "*";
        let harmless = satisfied || wildcard;
        if harmless {
            return Answer::Absent;
        }
        let alias = [&self.module[..], slice::from_ref(&self.import.name)].concat();
        Answer::Unresolved(format!("cyclic Rust import alias {}", alias.join("::")))
    }

    pub(super) fn waiting(&self) -> usize {
        let answers = [&self.brings.container.answer, &self.brings.value.answer];
        answers.into_iter().filter(|answer| answer.waits()).count()
    }
}

#[derive(Default)]
pub(super) struct UseLines<'a> {
    pub(super) lines: Vec<UseLine<'a>>,
    named: HashMap<Vec<String>, usize>,
    wildcards: HashMap<Vec<String>, Wildcards>,
}

#[derive(Default)]
struct Wildcards {
    open: Vec<usize>,
    closed: Vec<usize>,
}

impl<'a> UseLines<'a> {
    pub(super) fn add(&mut self, module: Vec<String>, import: &'a RustImport) -> Result<()> {
        let index = self.lines.len();
        match import.name.as_str() {
            "_" => return Ok(()),
            "*" => {
                let wildcards = self.wildcards.entry(module.clone()).or_default();
                let lines = match import.access {
                    Access::Public | Access::Limited => &mut wildcards.open,
                    Access::Private => &mut wildcards.closed,
                };
                lines.push(index);
            }
            name => {
                let key = [&module[..], &[name.to_owned()]].concat();
                let earlier = self.named.insert(key, index);
                ensure!(earlier.is_none(), "ambiguous Rust import binding {name}");
            }
        }
        self.lines.push(UseLine {
            import,
            module,
            brings: Answer::Waiting.into(),
            index,
        });
        Ok(())
    }

    pub(super) fn named(&self, key: &[String]) -> Option<&UseLine<'a>> {
        self.named.get(key).map(|index| &self.lines[*index])
    }

    pub(super) fn wildcards(&self, module: &[String]) -> impl Iterator<Item = &UseLine<'a>> {
        let wildcards = self.wildcards.get(module).into_iter();
        let indexes = wildcards.flat_map(|lines| lines.open.iter().chain(&lines.closed));
        indexes.map(|index| &self.lines[*index])
    }
}
