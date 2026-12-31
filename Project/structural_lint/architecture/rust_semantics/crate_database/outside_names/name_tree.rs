use hir_def::per_ns::Namespace;
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub const EVERYTHING: &str = "*";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Named {
    #[default]
    Alone,
    BeforeAWildcard,
}

#[derive(Clone, Default)]
pub(super) struct NameTree {
    names: BTreeMap<String, NameTree>,
    named: Named,
    rivals: HashSet<Namespace>,
}

impl NameTree {
    pub fn yield_to_a_rival(&mut self, path: &[String], space: Namespace) -> bool {
        let named = path.iter().fold(self, |tree, name| tree.inner(name));
        named.rivals.insert(space)
    }

    pub fn may_be_in(&self, space: Namespace) -> bool {
        !self.rivals.contains(&space)
    }

    pub fn add<'n>(&mut self, path: impl IntoIterator<Item = &'n str>) {
        let mut tree = self;
        for name in path {
            match name {
                EVERYTHING => tree.open(),
                name => tree = tree.inner(name),
            }
        }
    }

    pub fn inner(&mut self, name: &str) -> &mut Self {
        self.names.entry(name.to_owned()).or_default()
    }

    pub fn open(&mut self) {
        self.named = Named::BeforeAWildcard;
    }

    pub fn get(&self, name: &str) -> Option<&Self> {
        self.names.get(name)
    }

    pub fn holds(&self, path: &[String]) -> bool {
        path.iter()
            .try_fold(self, |tree, name| match name.as_str() {
                EVERYTHING => tree.is_opened().then_some(tree),
                name => tree.names.get(name),
            })
            .is_some()
    }

    pub fn is_opened(&self) -> bool {
        match self.named {
            Named::Alone => false,
            Named::BeforeAWildcard => true,
        }
    }

    pub fn is_a_place(&self) -> bool {
        self.is_opened() || !self.names.is_empty()
    }

    pub fn without(mut self, names: &BTreeSet<String>) -> Self {
        self.names.retain(|name, _| !names.contains(name));
        self
    }

    pub fn names(&self) -> impl Iterator<Item = (&String, &Self)> {
        self.names.iter()
    }
}
