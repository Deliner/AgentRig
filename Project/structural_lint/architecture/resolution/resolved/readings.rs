use crate::structural_lint::architecture::extraction::{Opening, both_conditions, in_every_build};
use std::collections::BTreeSet;

// DECISION: D105
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Given {
    #[default]
    Absent = 0,
    Guessed = 1,
    Sometimes = 2,
    Imported = 3,
    Declared = 4,
}

impl Given {
    pub fn sure(self) -> bool {
        match self {
            Self::Imported | Self::Declared => true,
            Self::Absent | Self::Guessed | Self::Sometimes => false,
        }
    }

    pub fn declared(self) -> bool {
        match self {
            Self::Declared => true,
            Self::Absent | Self::Guessed | Self::Sometimes | Self::Imported => false,
        }
    }

    pub fn at_times(self) -> Self {
        self.min(Self::Sometimes)
    }

    pub fn by_name(self) -> Self {
        match self {
            Self::Absent => Self::Absent,
            Self::Guessed | Self::Sometimes | Self::Imported | Self::Declared => Self::Imported,
        }
    }
}

// DECISION: D105
#[derive(Clone, Debug)]
pub struct Origin {
    pub paths: BTreeSet<String>,
    pub opening: Opening,
    pub conditional: bool,
}

// DECISION: D105
#[derive(Clone, Debug, Default)]
pub struct Outside {
    pub given: Given,
    pub origins: Vec<Origin>,
    pub conditions: Vec<String>,
}

impl Outside {
    pub fn surely(given: Given) -> Self {
        Self {
            given,
            ..Self::default()
        }
    }

    pub fn from_a_crate(paths: BTreeSet<String>, opening: Opening) -> Self {
        let origins = vec![Origin {
            paths,
            opening,
            conditional: false,
        }];
        Self {
            origins,
            ..Self::default()
        }
    }

    pub fn under(self, conditions: &[String]) -> Self {
        let conditions = both_conditions(self.conditions, conditions);
        Self { conditions, ..self }
    }

    pub fn or(self, other: Self) -> Self {
        Self {
            given: self.given.max(other.given),
            origins: [self.origins, other.origins].concat(),
            conditions: self.conditions,
        }
    }

    pub fn presumed(&self) -> Given {
        let origins = self.origins.iter();
        let supposed = origins.map(|origin| match origin.opening {
            Opening::Named => Given::Imported,
            Opening::Wildcard => Given::Guessed,
        });
        supposed.fold(self.given, Given::max)
    }
}

// DECISION: D136
#[derive(Clone)]
pub struct Reading {
    pub path: String,
    pub opened: Outside,
    pub level: usize,
}

impl Reading {
    fn beside(&self, other: &Self) -> bool {
        self.level == other.level
    }
}

// DECISION: D136
#[derive(Default)]
pub struct Chosen {
    pub taken: Vec<Reading>,
    pub guessed: Vec<Reading>,
}

impl Chosen {
    pub fn among(mut readings: Vec<Reading>, mut given: impl FnMut(&Outside) -> Given) -> Self {
        let mut chosen = Self::default();
        let mut sure = Vec::new();
        let mut last = Given::Absent;
        for level in readings.chunk_by(Reading::beside) {
            for reading in level {
                last = given(&reading.opened);
                match last {
                    Given::Absent => {}
                    Given::Guessed => chosen.guessed.push(reading.clone()),
                    Given::Sometimes => chosen.taken.push(reading.clone()),
                    Given::Imported | Given::Declared => {
                        sure.push(reading.opened.conditions.clone());
                        chosen.taken.push(reading.clone());
                    }
                }
            }
            let settled = in_every_build(&sure);
            if settled {
                let guessed = Vec::new();
                return Self { guessed, ..chosen };
            }
        }
        let untaken = chosen.taken.is_empty();
        match last {
            Given::Guessed if untaken => chosen.taken.extend(chosen.guessed.pop()),
            Given::Absent if untaken => return chosen.or_unknown(readings.pop()),
            Given::Absent
            | Given::Guessed
            | Given::Sometimes
            | Given::Imported
            | Given::Declared => {}
        }
        chosen
    }

    fn or_unknown(self, unknown: Option<Reading>) -> Self {
        let lone = self.guessed.len() == 1;
        let taken = match lone {
            true => self.guessed,
            false => Vec::from_iter(unknown),
        };
        let guessed = Vec::new();
        Self { taken, guessed }
    }
}
