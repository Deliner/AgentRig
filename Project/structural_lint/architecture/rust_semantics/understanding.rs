use super::{
    crate_database::{Loaded, WrittenNames, each_copy},
    crate_survey::Settling,
    file_walk::walk,
    meaning::{LineTable, Meaning, Project},
    name_asking::{Called, ImportMeanings, Records},
};
use anyhow::Result;
use std::{collections::BTreeMap, mem::take, path::Path};

type Answers<'a> = BTreeMap<&'a Path, Vec<Records<'a>>>;

// DECISION: D304
pub fn understand(project: Project<'_>) -> Result<Meaning<'_>> {
    let lines = LineTable::of(project);
    let mut written = WrittenNames::of(project);
    let mut settling = Settling::of(project, &lines);
    let (notes, answers) = loop {
        let settled = settling.settled(&written)?;
        let answers = answers(&settled.loaded, &lines)?;
        let known = !learnt(&answers, &mut written);
        if known {
            break (settled.notes, answers);
        }
    };
    let mut meaning = Meaning {
        gaps: notes.unread(),
        declarations: notes.declared,
        ..Meaning::default()
    };
    let mut imports = ImportMeanings::default();
    for copies in answers.into_values() {
        let mut records = Records::joined(copies);
        imports.add(take(&mut records.imports));
        meaning.add(records.finished());
    }
    meaning.uses.extend(imports.links(project.test_code));
    meaning.uses.retain(|link| link.place.file != link.target);
    Ok(meaning)
}

fn learnt(answers: &Answers<'_>, written: &mut WrittenNames) -> bool {
    let lacking = answers.values().flatten().flat_map(|copy| &copy.lacking);
    let fresh = lacking.filter(|path| written.add(path)).count();
    let rivals = answers.values().flatten().flat_map(|copy| &copy.rivals);
    let mut rivals = Vec::from_iter(rivals);
    rivals.sort_by(|one, other| one.path.cmp(&other.path));
    let yielding = rivals
        .into_iter()
        .filter(|rival| written.yield_to_a_rival(&rival.path, rival.space));
    fresh + yielding.count() > 0
}

fn answers<'a>(loaded: &Loaded<'a>, lines: &LineTable<'a>) -> Result<Answers<'a>> {
    let answered = each_copy(loaded, lines, walk)?;
    let mut answers = Answers::new();
    for (copy, answered) in loaded.copies.iter().zip(answered) {
        answers.entry(copy.home).or_default().push(answered);
    }
    let copies = || answers.values().flatten();
    let called = Called {
        arms: copies()
            .flat_map(|copy| copy.called.iter().copied())
            .collect(),
        places: copies()
            .flat_map(|copy| copy.expanded.iter().copied())
            .collect(),
    };
    for copy in answers.values_mut().flatten() {
        copy.read_unexpanded(&called);
    }
    Ok(answers)
}
