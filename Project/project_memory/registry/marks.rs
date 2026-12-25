use super::mentions::Numbers;
use super::source::Sources;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result, ensure};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

const LABELS: [&str; 2] = ["DECISION: ", "INVARIANT: "];

pub(super) struct Marked<'a> {
    pub numbers: &'a Numbers,
    pub decisions: &'a [super::catalog::Row],
}

// DECISION: D037
pub(super) fn check(context: &Context, files: &[PathBuf], marked: &Marked<'_>) -> Result<()> {
    let memory = Path::new(&context.config.paths.memory);
    let mut carrying = Vec::new();
    for file in files.iter().filter(|file| !file.starts_with(memory)) {
        let bytes = fs::read(context.root.join(file))?;
        let labelled = String::from_utf8(bytes)
            .is_ok_and(|text| LABELS.iter().any(|label| text.contains(label)));
        carrying.extend(labelled.then_some(file));
    }
    let mut sources = Sources::default();
    sources.prepare(carrying.iter().map(|file| context.root.join(file)))?;
    let live = marked.numbers.live();
    let mut found = BTreeSet::new();
    for file in carrying {
        let Some(source) = sources.inspect(&context.root.join(file))? else {
            continue;
        };
        for id in source.references() {
            let recorded = live.get(id).with_context(|| {
                format!(
                    "{}: {id} is not a recorded decision or invariant",
                    file.display()
                )
            })?;
            found.insert(recorded.clone());
        }
    }
    let unmarked: Vec<&str> = marked
        .decisions
        .iter()
        .map(|row| row.id.as_str())
        .filter(|id| !found.contains(*id))
        .collect();
    ensure!(
        unmarked.is_empty(),
        "a decision is marked in code: put `DECISION: ID` above the function or type it governs, or at the start of a file it governs as a whole: {}",
        unmarked.join(", ")
    );
    Ok(())
}
