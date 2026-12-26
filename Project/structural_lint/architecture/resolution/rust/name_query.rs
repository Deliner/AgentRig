use crate::structural_lint::architecture::extraction::{Access, PathEnd, RustItem};
use anyhow::{Context, Result};
use std::{collections::HashSet, path::Path};

pub(super) enum Located {
    Module(Vec<String>),
    Item(Vec<String>),
    External(String),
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

#[derive(Clone, Copy)]
pub(super) struct Wanted<'p> {
    pub(super) path: &'p str,
    pub(super) end: PathEnd,
}

#[derive(Clone, Copy)]
pub(super) struct Binding<'b> {
    pub(super) module: &'b [String],
    pub(super) name: &'b str,
    pub(super) end: PathEnd,
}

impl Binding<'_> {
    pub(super) fn key(&self) -> Vec<String> {
        [self.module, &[self.name.to_owned()]].concat()
    }

    pub(super) fn takes(&self, item: &RustItem) -> bool {
        match self.end {
            PathEnd::Module => item.is_type,
            PathEnd::Name => true,
        }
    }
}

pub(super) struct Query<'a> {
    pub(super) asker: Asker<'a>,
    written: Option<Vec<String>>,
    pub(super) failure: Option<String>,
    visiting: HashSet<(Vec<String>, PathEnd)>,
}

impl<'a> Query<'a> {
    pub(super) fn new(asker: Asker<'a>) -> Self {
        Self {
            asker,
            written: None,
            failure: None,
            visiting: HashSet::new(),
        }
    }

    pub(super) fn inside(&self, module: &[String]) -> bool {
        let written = self.written.as_ref();
        written.is_some_and(|written| written.starts_with(module))
    }

    pub(super) fn sees(&self, module: &[String], access: Access) -> bool {
        self.inside(module) || !access.private()
    }

    pub(super) fn within<T>(
        &mut self,
        module: &[String],
        search: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = self.written.replace(module.to_vec());
        let found = search(self);
        self.written = outer;
        found
    }

    pub(super) fn once<T>(
        &mut self,
        key: Vec<String>,
        end: PathEnd,
        search: impl FnOnce(&mut Self) -> T,
    ) -> Option<T> {
        let visit = (key, end);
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

pub(super) struct Choice {
    end: PathEnd,
    pub(super) found: Option<Located>,
}

impl Choice {
    pub(super) fn new(end: PathEnd) -> Self {
        Self { end, found: None }
    }

    pub(super) fn offer(&mut self, candidate: Option<Located>) {
        let replaces = match candidate {
            Some(Located::Item(_) | Located::External(_)) => true,
            Some(Located::Module(_)) => self.found.is_none(),
            None => false,
        };
        if replaces {
            self.found = candidate;
        }
    }

    pub(super) fn settled(&self) -> bool {
        match (&self.found, self.end) {
            (None, _) | (Some(Located::Module(_)), PathEnd::Name) => false,
            (Some(Located::Module(_)), PathEnd::Module)
            | (Some(Located::Item(_) | Located::External(_)), _) => true,
        }
    }
}
