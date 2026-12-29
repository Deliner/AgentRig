use std::collections::{BTreeMap, BTreeSet};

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
}

impl NameTree {
    pub fn add<'n>(&mut self, path: impl IntoIterator<Item = &'n str>) {
        path.into_iter().fold(self, |tree, name| tree.inner(name));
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
            .try_fold(self, |tree, name| tree.names.get(name))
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
