use super::read_sources::RustTexts;
use crate::structural_lint::architecture::contract_rules::Issue;
use crate::structural_lint::architecture::rust_semantics::Unopened;
use std::collections::BTreeSet;

pub(super) fn visibility_issues(unopened: &BTreeSet<Unopened<'_>>, read: &RustTexts) -> Vec<Issue> {
    let working = unopened.iter().filter(|item| {
        let mut tests = read.sources[item.place.file].facts.test_items.iter();
        !tests.any(|range| range.contains(&item.place.offset))
    });
    let unopened = working.map(|item| Issue {
        path: item.place.file.into(),
        line: Some(item.place.line),
        message: format!(
            "{name} is pub, but the entry {entry} does not open it with pub use; write pub(super), or no modifier when only this file uses it, and open it in the entry only when it is part of the directory's API",
            name = item.name,
            entry = item.entry.display()
        ),
    });
    let named = read.sources.iter().flat_map(|(path, source)| {
        source.facts.path_visibilities.iter().map(|found| Issue {
            path: path.clone(),
            line: Some(found.line),
            message: format!(
                "{written} names a directory by its path; write pub(super), pub on a field or a method, or pub on an item the entry opens",
                written = found.written
            ),
        })
    });
    unopened.chain(named).collect()
}
