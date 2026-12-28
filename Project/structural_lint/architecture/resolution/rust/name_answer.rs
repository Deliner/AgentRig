use crate::structural_lint::architecture::extraction::{PathEnd, both_conditions, in_every_build};
use anyhow::{Result, bail};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Located {
    Module(Vec<String>),
    Item(Vec<String>),
    External(String),
}

#[derive(Clone)]
pub(super) struct Found {
    pub(super) facades: Vec<Vec<String>>,
    pub(super) place: Located,
    pub(super) within: Option<Vec<String>>,
    pub(super) own: Option<Vec<String>>,
    pub(super) round: usize,
    pub(super) conditions: Vec<String>,
    pub(super) opened: bool,
}

impl Found {
    pub(super) fn at(place: Located) -> Self {
        Self {
            facades: Vec::new(),
            place,
            within: None,
            own: None,
            round: 0,
            conditions: Vec::new(),
            opened: false,
        }
    }

    pub(super) fn opened(self) -> Self {
        let opened = true;
        Self { opened, ..self }
    }

    pub(super) fn declared(place: Located, within: Option<Vec<String>>) -> Self {
        let own = within.clone();
        Self {
            within,
            own,
            ..Self::at(place)
        }
    }

    pub(super) fn after(self, round: usize) -> Self {
        let round = self.round.max(round);
        Self { round, ..self }
    }

    pub(super) fn imported(self) -> Self {
        let round = self.round + 1;
        let opened = false;
        Self {
            round,
            opened,
            ..self
        }
    }

    fn itself(self) -> Self {
        let within = self.own.clone();
        Self { within, ..self }
    }

    pub(super) fn under(self, conditions: &[String]) -> Self {
        let conditions = both_conditions(self.conditions, conditions);
        Self { conditions, ..self }
    }

    pub(super) fn behind(mut self, facade: &[String]) -> Self {
        self.facades.insert(0, facade.to_vec());
        self
    }

    fn earliest(self, other: Self) -> Self {
        let round = self.round.min(other.round);
        let same = self.place == other.place;
        let depth = |found: &Self| found.within.as_ref().map(Vec::len);
        let taken = match same {
            true => depth(&other) < depth(&self),
            false => other.round < self.round,
        };
        let earliest = if taken { other } else { self };
        Self { round, ..earliest }
    }

    pub(super) fn in_another_crate(self, origin: String) -> Self {
        Self {
            place: Located::External(origin),
            within: None,
            own: None,
            ..self
        }
    }
}

#[derive(Clone)]
pub(super) enum Answer {
    Found(Found),
    Waiting,
    Unresolved(String),
    Absent,
}

impl From<Option<Found>> for Answer {
    fn from(found: Option<Found>) -> Self {
        found.map_or(Self::Absent, Self::Found)
    }
}

impl Answer {
    pub(super) fn or(self, other: Self) -> Self {
        match (self, other) {
            (found @ Self::Found(_), _) | (_, found @ Self::Found(_)) => found,
            (Self::Waiting, _) | (_, Self::Waiting) => Self::Waiting,
            (doubt @ Self::Unresolved(_), _) | (_, doubt @ Self::Unresolved(_)) => doubt,
            (Self::Absent, Self::Absent) => Self::Absent,
        }
    }

    pub(super) fn earliest(self, other: Self) -> Self {
        match (self, other) {
            (Self::Found(first), Self::Found(second)) => Self::Found(first.earliest(second)),
            (first, second) => first.or(second),
        }
    }

    pub(super) fn map(self, change: impl FnOnce(Found) -> Found) -> Self {
        match self {
            Self::Found(found) => Self::Found(change(found)),
            Self::Waiting | Self::Unresolved(_) | Self::Absent => self,
        }
    }

    pub(super) fn known(&self) -> bool {
        match self {
            Self::Found(_) => true,
            Self::Waiting | Self::Unresolved(_) | Self::Absent => false,
        }
    }

    pub(super) fn conditions(&self) -> Option<&Vec<String>> {
        match self {
            Self::Found(found) => Some(&found.conditions),
            Self::Waiting | Self::Unresolved(_) | Self::Absent => None,
        }
    }

    pub(super) fn conditional(&self) -> bool {
        self.conditions().is_some_and(|written| !written.is_empty())
    }

    pub(super) fn among(self, written: &[Vec<String>]) -> Self {
        let always = in_every_build(written);
        self.map(|found| match always {
            true => Found {
                conditions: Vec::new(),
                ..found
            },
            false => found,
        })
    }

    pub(super) fn known_as(self) -> Option<Found> {
        match self {
            Self::Found(found) => Some(found),
            Self::Waiting | Self::Unresolved(_) | Self::Absent => None,
        }
    }

    pub(super) fn place(self) -> Option<Located> {
        self.known_as().map(|found| found.place)
    }

    pub(super) fn open(&self) -> bool {
        match self {
            Self::Found(found) => found.within.as_ref().is_none_or(Vec::is_empty),
            Self::Waiting | Self::Unresolved(_) | Self::Absent => false,
        }
    }

    pub(super) fn settles(&self) -> bool {
        match self {
            Self::Found(found) => match found.place {
                Located::Module(_) | Located::Item(_) => found.conditions.is_empty(),
                Located::External(_) => false,
            },
            Self::Waiting | Self::Unresolved(_) | Self::Absent => false,
        }
    }

    pub(super) fn in_round(&self, round: usize) -> bool {
        match self {
            Self::Found(found) => found.round <= round,
            Self::Waiting | Self::Unresolved(_) | Self::Absent => false,
        }
    }

    pub(super) fn brings_before(&self, place: &Located, round: usize) -> bool {
        match self {
            Self::Found(found) => found.place == *place && found.round < round,
            Self::Waiting | Self::Unresolved(_) | Self::Absent => false,
        }
    }

    pub(super) fn waits(&self) -> bool {
        match self {
            Self::Waiting => true,
            Self::Found(_) | Self::Unresolved(_) | Self::Absent => false,
        }
    }

    pub(super) fn found(self) -> Result<Found> {
        match self {
            Self::Found(found) => Ok(found),
            Self::Unresolved(reason) => bail!(reason),
            Self::Waiting | Self::Absent => bail!("the search for a Rust name is not finished"),
        }
    }
}

// DECISION: D136
#[derive(Clone)]
pub(super) struct Meaning {
    pub(super) answer: Answer,
    pub(super) guess: Option<Found>,
}

impl From<Answer> for Meaning {
    fn from(answer: Answer) -> Self {
        let guess = None;
        Self { answer, guess }
    }
}

impl Meaning {
    fn itself(self) -> Self {
        let answer = self.answer.map(Found::itself);
        Self { answer, ..self }
    }

    pub(super) fn module(&self) -> bool {
        match &self.answer {
            Answer::Found(found) => match found.place {
                Located::Module(_) => true,
                Located::Item(_) | Located::External(_) => false,
            },
            Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => false,
        }
    }

    pub(super) fn external(&self) -> bool {
        match &self.answer {
            Answer::Found(found) => match found.place {
                Located::External(_) => true,
                Located::Module(_) | Located::Item(_) => false,
            },
            Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => false,
        }
    }

    fn item(&self) -> bool {
        match &self.answer {
            Answer::Found(found) => match found.place {
                Located::Item(_) => true,
                Located::Module(_) | Located::External(_) => false,
            },
            Answer::Waiting | Answer::Unresolved(_) | Answer::Absent => false,
        }
    }

    pub(super) fn tells(&self) -> bool {
        self.answer.known() || self.guess.is_some()
    }

    pub(super) fn or(self, other: Self) -> Self {
        Self {
            answer: self.answer.or(other.answer),
            guess: self.guess.or(other.guess),
        }
    }

    pub(super) fn or_guessed(self, missing: String) -> Answer {
        match self.answer {
            Answer::Absent => self
                .guess
                .map_or(Answer::Unresolved(missing), Answer::Found),
            Answer::Found(_) | Answer::Waiting | Answer::Unresolved(_) => self.answer,
        }
    }

    fn beside(self, line: &Answer) -> Self {
        match (&self.answer, line) {
            (Answer::Absent, Answer::Absent) => Answer::from(self.guess).into(),
            (Answer::Absent, Answer::Waiting | Answer::Unresolved(_)) => line.clone().into(),
            (Answer::Absent, Answer::Found(_))
            | (Answer::Found(_) | Answer::Waiting | Answer::Unresolved(_), _) => self,
        }
    }
}

pub(super) struct Meanings {
    pub(super) missing: String,
    pub(super) container: Meaning,
    pub(super) value: Meaning,
}

impl From<Answer> for Meanings {
    fn from(answer: Answer) -> Self {
        Self {
            missing: String::new(),
            container: answer.clone().into(),
            value: answer.into(),
        }
    }
}

impl Meanings {
    pub(super) fn twofold(&self) -> bool {
        self.container.module() && self.value.item()
    }

    pub(super) fn sought(self, end: PathEnd) -> Answer {
        let sought = match end {
            PathEnd::Module => self.container,
            PathEnd::TypeFirst => self.container.or(self.value),
            PathEnd::Type if self.container.module() => self.value.or(self.container),
            PathEnd::Unwritten if self.value.item() => self.value.or(self.container),
            PathEnd::Type | PathEnd::Unwritten => self.container.or(self.value),
            PathEnd::Name => self.value.or(self.container),
        };
        sought.or_guessed(self.missing)
    }

    pub(super) fn imported(self, end: PathEnd) -> Self {
        let Self {
            missing,
            container,
            value,
        } = self;
        let (container, value) = match end {
            PathEnd::Module => (container.itself(), Answer::Absent.into()),
            PathEnd::TypeFirst | PathEnd::Type | PathEnd::Name | PathEnd::Unwritten => {
                (container, value)
            }
        };
        let either = container.clone().or(value.clone());
        let line = match either.guess {
            None => either.or_guessed(missing.clone()),
            Some(_) => either.answer,
        };
        Self {
            missing,
            container: container.beside(&line),
            value: value.beside(&line),
        }
    }
}
