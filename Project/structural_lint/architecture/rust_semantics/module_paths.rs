use super::{
    crate_database::{Builds, Loaded, WrittenNames, load},
    meaning::Project,
    name_resolution::names_to,
};
use anyhow::Result;
use base_db::{Crate, all_crates};
use hir_def::nameres::crate_def_map;
use hir_expand::Lookup;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

type ModulePaths<'a> = BTreeMap<&'a Path, BTreeSet<Vec<String>>>;

// DECISION: D304
pub fn module_paths(project: Project<'_>) -> Result<ModulePaths<'_>> {
    let builds = Builds::of(project);
    let loaded = load(project, &WrittenNames::of(project), &builds.chosen)?;
    let database = &loaded.database;
    let own = loaded.copies.iter().map(|copy| copy.root);
    let own = BTreeSet::from_iter(own);
    let mut paths = ModulePaths::new();
    for krate in all_crates(database).iter() {
        let ours = own.contains(&krate.root_file_id(database).file_id(database));
        if ours {
            paths_of(&loaded, *krate, &mut paths);
        }
    }
    Ok(paths)
}

fn paths_of<'a>(loaded: &Loaded<'a>, own: Crate, paths: &mut ModulePaths<'a>) {
    let db = &loaded.database;
    for (module, data) in crate_def_map(db, own).modules() {
        let calls = data.scope.all_macro_calls();
        let included = calls.filter_map(|call| call.lookup(db).include_file_id(db, call));
        let files = data.origin.file_id().into_iter().chain(included);
        let files = files.filter_map(|file| loaded.files.get(&file.file_id(db)));
        for file in files {
            paths.entry(file).or_default().insert(names_to(db, module));
        }
    }
}
