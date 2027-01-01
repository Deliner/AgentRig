use crate::structural_lint::architecture::rust_semantics::{
    meaning::OutsideName,
    name_resolution::{
        Answer, ImportLine, OpenedPath, Sure, UsedName, named_by, scopes, told_by_a_wildcard,
    },
};
use hir_def::per_ns::Namespace;
use ide_db::RootDatabase;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
enum Beginning {
    ANamedLine,
    AWildcard,
}

pub(super) struct Heard {
    pub space: Namespace,
    pub answer: Answer,
    pub lacking: BTreeSet<Vec<String>>,
}

impl Heard {
    pub fn is_missing(&self) -> bool {
        self.answer.is_missing()
    }

    pub fn is_certain(&self) -> bool {
        !self.is_missing() && self.answer.sure < Sure::Likely
    }

    pub fn is_own(&self) -> bool {
        match self.answer.sure {
            Sure::Own => !self.is_missing(),
            Sure::Outside | Sure::Likely | Sure::Supposed => false,
        }
    }

    pub fn is_a_guess(&self) -> bool {
        match (self.space, self.answer.sure) {
            (_, Sure::Likely) | (Namespace::Macros, Sure::Outside) => !self.is_missing(),
            (_, Sure::Own | Sure::Supposed)
            | (Namespace::Types | Namespace::Values, Sure::Outside) => false,
        }
    }

    pub fn is_told(&self) -> bool {
        !self.is_missing() && !self.is_a_guess()
    }

    fn first_name(&self) -> Option<&UsedName> {
        self.answer.lines.last()
    }

    fn begins_with(&self, beginning: Beginning) -> bool {
        let first = self.first_name();
        let own_name = first.map(|line| line.words.own_name());
        match beginning {
            Beginning::ANamedLine => own_name.is_some_and(|name| name.is_some()),
            Beginning::AWildcard => own_name.is_some_and(|name| name.is_none()),
        }
    }

    pub fn outside_names(&self) -> Vec<OutsideName> {
        let Answer {
            outside,
            named,
            opened,
            ..
        } = &self.answer;
        let outside = outside.iter().map(|path| (path, *named));
        let opened = opened.iter().map(|(path, opened)| (path, opened.named));
        let names = outside.chain(opened).map(|(path, told)| OutsideName {
            text: path.join("::"),
            told_before: path.get(..told).unwrap_or_default().join("::"),
        });
        names.collect()
    }
}

pub struct Hearing(pub(super) Vec<Heard>);

impl Hearing {
    pub(super) fn of(db: &RootDatabase, mut heard: Vec<Heard>) -> Self {
        let is_named = |heard: &&Heard| heard.is_own() && heard.begins_with(Beginning::ANamedLine);
        let named = heard.iter().filter(is_named).filter_map(Heard::first_name);
        let named = Vec::from_iter(named.cloned());
        heard.retain(|heard| {
            let hidden = heard.first_name().is_some_and(|further| {
                let mut nearer = named.iter().filter(|named| named.space == further.space);
                nearer.any(|named| scopes(db, named.module).contains(&further.module))
            });
            !hidden || !heard.begins_with(Beginning::AWildcard)
        });
        Self(heard)
    }

    pub fn names_another_crate(&self) -> bool {
        self.0.iter().any(|heard| !heard.answer.outside.is_empty())
    }

    pub fn other_crates_names(&self, space: Namespace) -> impl Iterator<Item = &Vec<String>> {
        let heard = self.0.iter().filter(move |heard| heard.space == space);
        heard.flat_map(|heard| &heard.answer.outside)
    }

    pub(super) fn held(&self) -> impl Iterator<Item = &Heard> {
        let certain = self.is_certain();
        let heard = self.0.iter();
        heard.filter(move |heard| !certain || heard.is_certain())
    }

    pub fn is_missing(&self) -> bool {
        self.0.iter().all(Heard::is_missing)
    }

    pub fn is_certain(&self) -> bool {
        self.0.iter().any(Heard::is_certain)
    }

    pub fn behind(mut self, db: &RootDatabase, wildcard: &ImportLine, names: usize) -> Self {
        for Heard { answer, .. } in &mut self.0 {
            answer.named = named_by(db, wildcard, answer, names);
            for (path, opened) in &mut answer.opened {
                let left = opened.left;
                let told = told_by_a_wildcard(db, wildcard, OpenedPath { path, left }, names);
                opened.named = told.max(opened.named);
                opened.left = opened.left.min(names.saturating_sub(1));
            }
        }
        self
    }
}
