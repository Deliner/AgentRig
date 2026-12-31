use crate::structural_lint::architecture::rust_semantics::{
    meaning::OutsideName,
    name_resolution::{Answer, ImportLine, OpenedPath, Sure, named_by, told_by_a_wildcard},
};
use hir_def::per_ns::Namespace;
use ide_db::RootDatabase;
use std::collections::BTreeSet;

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
