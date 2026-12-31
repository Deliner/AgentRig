use super::{
    build_conditions::{Conditions, chosen_builds, unread},
    survey::survey,
    survey_notes::SurveyNotes,
};
use crate::structural_lint::architecture::rust_semantics::{
    crate_database::{CrateMentions, Known, Loaded, NamedFiles, WrittenNames, each_copy, load},
    meaning::{LineTable, Noted, Project},
};
use anyhow::Result;

pub struct Settled<'a> {
    pub loaded: Loaded<'a>,
    pub notes: SurveyNotes<'a>,
}

pub struct Settling<'l, 'a> {
    project: Project<'a>,
    lines: &'l LineTable<'a>,
    mentions: CrateMentions<'a>,
    conditions: Conditions<'a>,
    files: NamedFiles<'a>,
}

impl<'l, 'a> Settling<'l, 'a> {
    pub fn of(project: Project<'a>, lines: &'l LineTable<'a>) -> Self {
        Self {
            project,
            lines,
            mentions: CrateMentions::of(project),
            conditions: Conditions::mentioned_in(project),
            files: NamedFiles::default(),
        }
    }

    pub fn settled(&mut self, written: &WrittenNames) -> Result<Settled<'a>> {
        let mut builds = chosen_builds(&self.conditions);
        loop {
            let known = Known {
                names: written,
                mentions: &self.mentions,
                files: &self.files,
            };
            let loaded = load(self.project, known, &builds)?;
            let surveys = each_copy(&loaded, self.lines, |copy, sources| {
                survey(copy, sources, &self.conditions)
            })?;
            let mut fresh = false;
            for (copy, notes) in loaded.copies.iter().zip(&surveys) {
                fresh |= self.files.learn(self.project, copy.home, &notes.asked);
            }
            let mut notes = SurveyNotes::joined(surveys);
            let misread = self.conditions.learn(&notes.conditions);
            let wanted = chosen_builds(&self.conditions);
            let settled = !fresh && !misread && wanted == builds;
            if settled {
                let unread = unread(&self.conditions, &builds).into_iter();
                notes.gaps.extend(unread.map(|place| Noted {
                    place,
                    text: "Rust conditional expansion is not analyzed".to_owned(),
                }));
                return Ok(Settled { loaded, notes });
            }
            if misread {
                self.conditions.forget_the_lines();
            }
            builds = wanted;
        }
    }
}
