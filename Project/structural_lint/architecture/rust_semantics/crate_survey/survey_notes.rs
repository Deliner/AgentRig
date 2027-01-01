use super::build_conditions::Conditions;
use crate::structural_lint::architecture::rust_semantics::{
    crate_database::AskedFile,
    meaning::{Link, Noted},
};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct SurveyNotes<'a> {
    pub conditions: Conditions<'a>,
    pub asked: BTreeSet<AskedFile<'a>>,
    pub declared: BTreeSet<Link<'a>>,
    pub missing: BTreeSet<Noted<'a>>,
    pub gaps: BTreeSet<Noted<'a>>,
}

impl<'a> SurveyNotes<'a> {
    pub fn joined(surveys: Vec<Self>) -> Self {
        let mut joined = Self::default();
        for survey in surveys {
            let Self {
                conditions,
                asked,
                declared,
                missing,
                gaps,
            } = survey;
            joined.conditions.add(&conditions);
            joined.asked.extend(asked);
            joined.declared.extend(declared);
            joined.missing.extend(missing);
            joined.gaps.extend(gaps);
        }
        joined
    }

    pub fn unread(&self) -> BTreeSet<Noted<'a>> {
        let sourced = self.declared.iter().map(|line| line.place);
        let sourced = BTreeSet::from_iter(sourced);
        let missing = self.missing.iter();
        let missing = missing.filter(|line| !sourced.contains(&line.place));
        self.gaps.iter().chain(missing).cloned().collect()
    }
}
