use super::import_line::{LinePlace, LineWords};
use base_db::EditionedFileId;
use hir_def::{ModuleDefId, ModuleId, per_ns::Namespace};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub enum Found {
    Missing,
    InPlace,
    From(ModuleId),
    Written(EditionedFileId),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sure {
    Own = 0,
    Outside = 1,
    Likely = 2,
    Supposed = 3,
}

#[derive(Clone, PartialEq, Eq)]
pub struct UsedName {
    pub module: ModuleId,
    pub line: LinePlace,
    pub words: LineWords,
    pub space: Namespace,
    pub names_behind: usize,
}

#[derive(Clone, Copy)]
pub enum Way {
    Name,
    Wildcard,
    Prelude,
}

#[derive(Clone, Copy)]
pub struct OpenedName {
    pub named: usize,
    pub left: usize,
}

#[derive(Clone, Copy)]
pub struct OpenedPath<'p> {
    pub path: &'p [String],
    pub left: usize,
}

#[derive(Clone)]
pub struct Answer {
    pub found: Found,
    pub sure: Sure,
    pub named: usize,
    pub left: Option<usize>,
    pub owner: Option<String>,
    pub outside: BTreeSet<Vec<String>>,
    pub opened: BTreeMap<Vec<String>, OpenedName>,
    pub procedures: BTreeSet<String>,
    pub lines: Vec<UsedName>,
    pub definition: Option<ModuleDefId>,
    pub way: Way,
    pub gives_way: bool,
}

impl Answer {
    pub fn of(found: Found, sure: Sure) -> Self {
        Self {
            found,
            sure,
            named: 0,
            left: None,
            owner: None,
            outside: BTreeSet::new(),
            opened: BTreeMap::new(),
            procedures: BTreeSet::new(),
            lines: Vec::new(),
            definition: None,
            way: Way::Name,
            gives_way: false,
        }
    }

    pub fn missing() -> Self {
        Self::of(Found::Missing, Sure::Supposed)
    }

    pub fn take_at(&mut self, found: Found) {
        match self.found {
            Found::Missing => {}
            Found::InPlace | Found::From(_) | Found::Written(_) => self.found = found,
        }
    }

    pub fn outside_length(&self) -> usize {
        self.outside.first().map_or(0, Vec::len)
    }

    pub fn is_missing(&self) -> bool {
        match self.found {
            Found::Missing => true,
            Found::InPlace | Found::From(_) | Found::Written(_) => false,
        }
    }
}
