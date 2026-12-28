use super::name_answer::{Answer, Found, Located};
use crate::structural_lint::architecture::extraction::{Access, Namespace, PathEnd, RustItem};
use std::{
    collections::{BTreeSet, HashMap},
    path::Path,
};

pub(super) enum Asker<'a> {
    File(&'a Path),
    OtherCrate,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Viewer {
    OtherCrate,
    Module(Vec<String>),
    Anywhere,
}

impl Viewer {
    fn through(&self, facade: &[String]) -> Self {
        match self {
            Self::Module(viewer) => {
                let shared = viewer
                    .iter()
                    .zip(facade)
                    .take_while(|(one, two)| one == two);
                Self::Module(shared.map(|(name, _)| name.clone()).collect())
            }
            Self::OtherCrate | Self::Anywhere => self.clone(),
        }
    }
}

// DECISION: D136
#[derive(Clone, Copy)]
pub(super) enum Skipped {
    Nothing,
    Line(usize),
    Waiting(usize),
}

pub(super) struct Query {
    pub(super) viewer: Viewer,
    pub(super) skipped: Skipped,
}

impl Query {
    pub(super) fn settled(viewer: Viewer) -> Self {
        let skipped = Skipped::Nothing;
        Self { viewer, skipped }
    }

    pub(super) fn inside(&self, module: &[String]) -> bool {
        match &self.viewer {
            Viewer::OtherCrate => false,
            Viewer::Module(viewer) => viewer.starts_with(module),
            Viewer::Anywhere => true,
        }
    }

    pub(super) fn sees(&self, module: &[String], access: Access) -> bool {
        match access {
            Access::Public => true,
            Access::Limited => self.inside(&[]),
            Access::Private => self.inside(module),
        }
    }

    pub(super) fn seen(&self, found: Found) -> Option<Found> {
        let owner = found.within.as_ref();
        let open = owner.is_none_or(|owner| self.inside(owner));
        open.then_some(found)
    }

    pub(super) fn known(&self, round: usize) -> usize {
        match self.viewer {
            Viewer::OtherCrate => 0,
            Viewer::Module(_) | Viewer::Anywhere => round,
        }
    }

    pub(super) fn from(&self, module: &[String]) -> Self {
        let viewer = Viewer::Module(module.to_vec());
        let skipped = self.skipped;
        Self { viewer, skipped }
    }

    pub(super) fn through(&self, facade: &[String]) -> Self {
        Self {
            viewer: self.viewer.through(facade),
            skipped: self.skipped,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Container,
    Value,
    Constant,
}

const CONTAINERS: &[Kind] = &[Kind::Container];
const VALUES: &[Kind] = &[Kind::Value];
const EITHER: &[Kind] = &[Kind::Container, Kind::Value];
const CONSTANTS: &[Kind] = &[Kind::Constant];
const ARGUMENTS: &[Kind] = &[Kind::Container, Kind::Constant];

impl Kind {
    pub fn named_in(namespace: Namespace) -> &'static [Self] {
        match namespace {
            Namespace::Types => CONTAINERS,
            Namespace::Values => VALUES,
            Namespace::Constants => CONSTANTS,
            Namespace::Arguments => ARGUMENTS,
        }
    }

    pub(super) fn takes_modules(self) -> bool {
        match self {
            Self::Container => true,
            Self::Value | Self::Constant => false,
        }
    }

    pub(super) fn namespace(self) -> Namespace {
        match self {
            Self::Container => Namespace::Types,
            Self::Value => Namespace::Values,
            Self::Constant => Namespace::Constants,
        }
    }

    pub(super) fn takes(self, item: &RustItem) -> bool {
        match self {
            Self::Container => item.namespace.holds_types(),
            Self::Value => item.namespace.holds_values(),
            Self::Constant => item.namespace.holds_constants(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Wanted<'p> {
    pub(super) path: &'p str,
    pub(super) end: PathEnd,
}

impl<'p> Wanted<'p> {
    pub(super) fn called(path: &'p str) -> Self {
        let end = PathEnd::Name;
        Self { path, end }
    }

    pub(super) fn first(&self) -> &'p str {
        self.path.split("::").next().unwrap_or(self.path)
    }

    pub(super) fn kinds(&self) -> &'static [Kind] {
        let continues = self.path.contains("::");
        match self.end {
            PathEnd::Module => CONTAINERS,
            _ if continues => CONTAINERS,
            PathEnd::TypeFirst | PathEnd::Type | PathEnd::Name | PathEnd::Unwritten => EITHER,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Binding<'b> {
    pub(super) module: &'b [String],
    pub(super) name: &'b str,
    pub(super) key: &'b [String],
    pub(super) kind: Kind,
    pub(super) round: usize,
}

// DECISION: D136
pub(super) fn within(module: &[String], access: Access) -> Option<Vec<String>> {
    match access {
        Access::Public => None,
        Access::Limited => Some(Vec::new()),
        Access::Private => Some(module.to_vec()),
    }
}

pub(super) fn key(module: &[String], name: &str) -> Vec<String> {
    [module, &[name.to_owned()]].concat()
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Visit {
    pub(super) module: Vec<String>,
    pub(super) asking: Option<Vec<String>>,
    pub(super) viewer: Viewer,
    pub(super) round: usize,
    pub(super) conditional: bool,
}

// DECISION: D136
#[derive(Default)]
pub(super) struct Reached {
    pub(super) disputed: Vec<Disputed>,
    pub(super) visited: HashMap<Visit, Answer>,
    pub(super) guesses: Guesses,
    pub(super) asking: Option<Vec<String>>,
    pub(super) conditional: bool,
}

#[derive(Clone)]
pub(super) struct Disputed {
    pub(super) module: Vec<String>,
    pub(super) gives: Option<Found>,
}

impl Reached {
    pub(super) fn past_the_crate(&mut self, path: String, conditions: &[String]) {
        let steady = conditions.is_empty() && !self.conditional;
        let steady = steady.then(|| path.clone());
        self.guesses.steady.extend(steady);
        self.guesses.external.insert(path);
    }

    pub(super) fn past(&self, module: &[String]) -> Self {
        self.supposing(module, None)
    }

    pub(super) fn supposing(&self, module: &[String], gives: Option<Found>) -> Self {
        let module = module.to_vec();
        let disputed = [&self.disputed[..], &[Disputed { module, gives }]].concat();
        Self {
            disputed,
            ..Self::default()
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Guesses {
    pub(super) imported: Option<Found>,
    pub(super) generated: Option<Located>,
    pub(super) variant: Option<Located>,
    pub(super) external: BTreeSet<String>,
    pub(super) steady: BTreeSet<String>,
    pub(super) made: bool,
}
