use crate::structural_lint::architecture::extraction::{Access, PathEnd, RustItem};
use anyhow::{Context, Result};
use std::{collections::HashSet, path::Path};

pub(super) enum Located {
    Module(Vec<String>),
    Item(Vec<String>),
    External(String),
}

impl Located {
    pub(super) fn module(&self) -> Option<&[String]> {
        match self {
            Self::Module(module) => Some(module),
            Self::Item(_) | Self::External(_) => None,
        }
    }
}

pub(super) enum Asker<'a> {
    File(&'a Path),
    OtherCrate,
}

impl Asker<'_> {
    pub(super) fn stops_at_item(&self, facade: &Path) -> bool {
        match self {
            Self::File(source) => *source != facade,
            Self::OtherCrate => true,
        }
    }

    pub(super) fn stops_at_external(&self, facade: &Path) -> bool {
        match self {
            Self::File(source) => *source != facade,
            Self::OtherCrate => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    Container,
    Item,
}

impl Kind {
    pub(super) fn takes_modules(self) -> bool {
        match self {
            Self::Container => true,
            Self::Item => false,
        }
    }

    pub(super) fn takes(self, item: &RustItem) -> bool {
        match self {
            Self::Container => item.is_type,
            Self::Item => true,
        }
    }

    fn alone(self) -> &'static [Self] {
        match self {
            Self::Container => &[Self::Container],
            Self::Item => &[Self::Item],
        }
    }

    fn sought(end: PathEnd) -> &'static [Self] {
        match end {
            PathEnd::Module => Self::Container.alone(),
            PathEnd::Import => &[Self::Container, Self::Item],
            PathEnd::Name => &[Self::Item, Self::Container],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Wanted<'p> {
    pub(super) path: &'p str,
    pub(super) kinds: &'static [Kind],
}

impl<'p> Wanted<'p> {
    pub(super) fn written(path: &'p str, end: PathEnd) -> Self {
        let kinds = Kind::sought(end);
        Self { path, kinds }
    }

    pub(super) fn only(path: &'p str, kind: Kind) -> Self {
        let kinds = kind.alone();
        Self { path, kinds }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Binding<'b> {
    pub(super) module: &'b [String],
    pub(super) name: &'b str,
    pub(super) kind: Kind,
}

impl Binding<'_> {
    pub(super) fn key(&self) -> Vec<String> {
        [self.module, &[self.name.to_owned()]].concat()
    }
}

pub(super) struct Query<'a> {
    pub(super) asker: Asker<'a>,
    pub(super) viewer: Option<Vec<String>>,
    pub(super) failure: Option<String>,
    visiting: HashSet<(Vec<String>, Kind)>,
}

impl<'a> Query<'a> {
    pub(super) fn new(asker: Asker<'a>) -> Self {
        Self {
            asker,
            viewer: None,
            failure: None,
            visiting: HashSet::new(),
        }
    }

    pub(super) fn inside(&self, module: &[String]) -> bool {
        let viewer = self.viewer.as_ref();
        viewer.is_some_and(|viewer| viewer.starts_with(module))
    }

    pub(super) fn sees(&self, module: &[String], access: Access) -> bool {
        self.inside(module) || !access.private()
    }

    pub(super) fn within<T>(
        &mut self,
        module: &[String],
        search: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.viewed_by(Some(module.to_vec()), search)
    }

    pub(super) fn through<T>(
        &mut self,
        module: &[String],
        search: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let viewer = self.viewer.as_ref();
        let both = viewer.map(|viewer| {
            let shared = viewer
                .iter()
                .zip(module)
                .take_while(|(one, two)| one == two);
            shared.map(|(name, _)| name.clone()).collect()
        });
        self.viewed_by(both, search)
    }

    fn viewed_by<T>(
        &mut self,
        viewer: Option<Vec<String>>,
        search: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = std::mem::replace(&mut self.viewer, viewer);
        let found = search(self);
        self.viewer = outer;
        found
    }

    pub(super) fn once<T>(
        &mut self,
        key: Vec<String>,
        kind: Kind,
        search: impl FnOnce(&mut Self) -> T,
    ) -> Option<T> {
        let visit = (key, kind);
        let repeated = !self.visiting.insert(visit.clone());
        if repeated {
            return None;
        }
        let found = search(self);
        self.visiting.remove(&visit);
        Some(found)
    }

    pub(super) fn fail(&mut self, reason: String) {
        self.failure.get_or_insert(reason);
    }

    pub(super) fn answer(self, found: Option<Located>) -> Result<Located> {
        found.with_context(|| self.failure.unwrap_or_default())
    }
}
