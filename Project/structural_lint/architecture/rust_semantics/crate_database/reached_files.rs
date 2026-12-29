use crate::structural_lint::architecture::rust_semantics::meaning::{
    Project, folder, is_entry, normal,
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

pub(super) fn reached<'a>(project: Project<'a>, root: &Path) -> BTreeSet<&'a Path> {
    let mut reached = BTreeSet::new();
    let mut homes = vec![folder(root).to_owned()];
    while let Some(home) = homes.pop() {
        let inside = project
            .texts
            .iter()
            .filter(|(file, _)| file.starts_with(&home));
        for (file, text) in inside {
            let fresh = reached.insert(file.as_path());
            if fresh {
                homes.extend(named_above(file, text));
            }
        }
    }
    reached
}

fn named_above(file: &Path, text: &str) -> Vec<PathBuf> {
    let quoted = text.split('"').filter(|text| text.starts_with("../"));
    let named = quoted.map(|text| normal(&folder(file).join(text)));
    named
        .flat_map(|named| [children(&named), named])
        .filter(|home| !home.as_os_str().is_empty())
        .collect()
}

fn children(file: &Path) -> PathBuf {
    match is_entry(file) {
        true => folder(file).to_owned(),
        false => file.with_extension(""),
    }
}
