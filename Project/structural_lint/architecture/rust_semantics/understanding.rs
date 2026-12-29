use super::{
    crate_database::{Builds, CrateCopy, Loaded, WrittenNames, load},
    file_walk::walk,
    meaning::{LineTable, Meaning, Noted, Project},
    name_asking::{ImportMeanings, Records, Sources},
};
use crate::system_access::parallel_map::in_parallel;
use anyhow::Result;
use ide_db::RootDatabase;
use std::{
    collections::{BTreeMap, BTreeSet},
    mem::take,
    path::Path,
    sync::{Mutex, PoisonError},
};

type Answers<'a> = BTreeMap<&'a Path, Vec<Records<'a>>>;

struct Task<'l, 'a> {
    database: Mutex<RootDatabase>,
    copy: &'l CrateCopy<'a>,
}

// DECISION: D304
pub fn understand(project: Project<'_>) -> Result<Meaning<'_>> {
    let builds = Builds::of(project);
    let lines = LineTable::of(project);
    let mut written = WrittenNames::of(project);
    let answers = loop {
        let answers = answers(&load(project, &written, &builds.chosen)?, &lines)?;
        let settled = !learnt(&answers, &mut written);
        if settled {
            break answers;
        }
    };
    let mut meaning = Meaning::default();
    let mut imports = ImportMeanings::default();
    for copies in answers.into_values() {
        let mut records = Records::joined(copies);
        imports.add(take(&mut records.imports));
        meaning.add(records.finished());
    }
    meaning.uses.extend(imports.links());
    meaning.uses.retain(|link| link.place.file != link.target);
    let unread = builds.left > 0;
    if unread {
        meaning.gaps.extend(project.roots.iter().map(|root| Noted {
            place: lines.place(root, 0),
            text: "Rust conditional expansion is not analyzed".to_owned(),
        }));
    }
    Ok(meaning)
}

fn learnt(answers: &Answers<'_>, written: &mut WrittenNames) -> bool {
    let lacking = answers.values().flatten().flat_map(|copy| &copy.lacking);
    let fresh = lacking.filter(|path| written.add(path));
    fresh.count() > 0
}

fn answers<'a>(loaded: &Loaded<'a>, lines: &LineTable<'a>) -> Result<Answers<'a>> {
    let tasks = loaded.copies.iter().map(|copy| Task {
        database: Mutex::new(loaded.database.clone()),
        copy,
    });
    let files = &loaded.files;
    let answered = in_parallel(&Vec::from_iter(tasks), |task| {
        let database = task.database.lock();
        let database = &database.unwrap_or_else(PoisonError::into_inner);
        walk(
            task.copy,
            &Sources {
                database,
                files,
                lines,
            },
        )
    })?;
    let mut answers = Answers::new();
    for (copy, answered) in loaded.copies.iter().zip(answered) {
        answers.entry(copy.home).or_default().push(answered);
    }
    let called = answers.values().flatten().flat_map(|copy| &copy.called);
    let called = BTreeSet::from_iter(called.copied());
    for copy in answers.values_mut().flatten() {
        copy.read_uncalled(&called);
    }
    Ok(answers)
}
