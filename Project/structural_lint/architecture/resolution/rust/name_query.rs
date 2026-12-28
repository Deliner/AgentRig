use super::name_answer::Found;
use crate::structural_lint::architecture::extraction::{Access, PathEnd, RustItem};
use std::path::Path;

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
        self.inside(module) || !access.private()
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
pub(super) enum Kind {
    Container,
    Value,
}

impl Kind {
    pub(super) fn takes_modules(self) -> bool {
        match self {
            Self::Container => true,
            Self::Value => false,
        }
    }

    pub(super) fn takes(self, item: &RustItem) -> bool {
        match self {
            Self::Container => item.namespace.holds_types(),
            Self::Value => item.namespace.holds_values(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Around<'a> {
    pub(super) scope: &'a [String],
    pub(super) wildcards: &'a [String],
}

#[derive(Clone, Copy)]
pub(super) struct Wanted<'p> {
    pub(super) path: &'p str,
    pub(super) end: PathEnd,
}

#[derive(Clone, Copy)]
pub(super) struct Binding<'b> {
    pub(super) module: &'b [String],
    pub(super) name: &'b str,
    pub(super) key: &'b [String],
    pub(super) kind: Kind,
    pub(super) round: usize,
}

pub(super) fn key(module: &[String], name: &str) -> Vec<String> {
    [module, &[name.to_owned()]].concat()
}
