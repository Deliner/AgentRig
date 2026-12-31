use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place<'a> {
    pub file: &'a Path,
    pub offset: usize,
    pub line: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Link<'a> {
    pub place: Place<'a>,
    pub target: &'a Path,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Embedded<'a> {
    pub place: Place<'a>,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Noted<'a> {
    pub place: Place<'a>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Outside<'a> {
    pub place: Place<'a>,
    pub owner: Option<String>,
    pub names: Vec<OutsideName>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OutsideName {
    pub text: String,
    pub told_before: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unopened<'a> {
    pub place: Place<'a>,
    pub name: String,
    pub entry: &'a Path,
}

#[derive(Debug, Default)]
pub struct Meaning<'a> {
    pub read: BTreeSet<&'a Path>,
    pub uses: BTreeSet<Link<'a>>,
    pub declarations: BTreeSet<Link<'a>>,
    pub embedded: BTreeSet<Embedded<'a>>,
    pub outside: BTreeSet<Outside<'a>>,
    pub gaps: BTreeSet<Noted<'a>>,
    pub unopened: BTreeSet<Unopened<'a>>,
}

impl Meaning<'_> {
    pub fn add(&mut self, other: Self) {
        let Self {
            read,
            uses,
            declarations,
            embedded,
            outside,
            gaps,
            unopened,
        } = other;
        self.read.extend(read);
        self.uses.extend(uses);
        self.declarations.extend(declarations);
        self.embedded.extend(embedded);
        self.outside.extend(outside);
        self.gaps.extend(gaps);
        self.unopened.extend(unopened);
    }
}
