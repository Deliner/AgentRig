use super::condition_parts::Given;
use hir::InFile;
use std::{collections::HashMap, mem::take};
use syntax::TextRange;

type Written = InFile<TextRange>;

#[derive(Default)]
pub struct RecalledConditions {
    known: HashMap<Written, Given>,
    known_before: HashMap<Written, Given>,
    answered: HashMap<Written, Given>,
}

impl RecalledConditions {
    pub fn learn(&mut self, written: Written, given: Given) {
        self.known.insert(written, given);
    }

    pub fn of(&self, written: Written) -> Option<&Given> {
        self.known.get(&written)
    }

    pub fn recall(&mut self, written: Written) -> Given {
        let given = self.of(written).cloned().unwrap_or_default();
        let answered = self.answered.entry(written);
        answered.or_insert_with(|| given.clone());
        given
    }

    pub fn settle(&mut self) -> bool {
        let answered = take(&mut self.answered);
        let mut answered = answered.iter();
        let outdated = answered.any(|(written, given)| {
            let known = self.of(*written);
            known.is_some_and(|known| known != given)
        });
        let unsettled = outdated && self.known != self.known_before;
        if unsettled {
            self.known_before.clone_from(&self.known);
        }
        !unsettled
    }
}
