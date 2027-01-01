use super::settling::Settling;
use crate::structural_lint::architecture::rust_semantics::{
    crate_database::{Loaded, WrittenNames},
    meaning::{LineTable, Noted, Project},
};
use anyhow::Result;
use base_db::{Crate, all_crates};
use hir_def::{ModuleId, nameres::crate_def_map};
use hir_expand::Lookup;
use ide_db::RootDatabase;
use span::Edition;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
};

type Paths<'a> = BTreeMap<&'a Path, BTreeSet<Vec<String>>>;

#[derive(Default)]
pub struct ModulePaths<'a> {
    pub files: Paths<'a>,
    pub gaps: BTreeSet<Noted<'a>>,
}

// DECISION: D304
pub fn module_paths<'a>(
    project: Project<'a>,
    tested: &BTreeMap<PathBuf, Edition>,
) -> Result<ModulePaths<'a>> {
    let nothing_is_asked = tested.is_empty();
    if nothing_is_asked {
        return Ok(ModulePaths::default());
    }
    let lines = LineTable::of(project);
    let settled = Settling::of(project, &lines).settled(&WrittenNames::of(project))?;
    let loaded = &settled.loaded;
    let database = &loaded.database;
    let own = loaded.copies.iter();
    let own = own.filter_map(|copy| Some((copy.root, *tested.get(copy.home)?)));
    let own = HashMap::<_, _>::from_iter(own);
    let mut files = Paths::new();
    for krate in all_crates(database).iter() {
        if let Some(edition) = own.get(&krate.root_file_id(database).file_id(database)) {
            paths_of(loaded, *krate, *edition, &mut files);
        }
    }
    let gaps = settled.notes.unread();
    Ok(ModulePaths { files, gaps })
}

fn paths_of<'a>(loaded: &Loaded<'a>, own: Crate, edition: Edition, paths: &mut Paths<'a>) {
    let db = &loaded.database;
    for (module, data) in crate_def_map(db, own).modules() {
        let calls = data.scope.all_macro_calls();
        let included = calls.filter_map(|call| call.lookup(db).include_file_id(db, call));
        let files = data.origin.file_id().into_iter().chain(included);
        let files = files.filter_map(|file| loaded.files.get(&file.file_id(db)));
        for file in files {
            paths
                .entry(file)
                .or_default()
                .insert(printed(db, module, edition));
        }
    }
}

fn printed(db: &RootDatabase, module: ModuleId, edition: Edition) -> Vec<String> {
    let mut around = hir::Module::from(module).path_to_root(db);
    around.reverse();
    let names = around.into_iter().filter_map(|module| module.name(db));
    names
        .map(|name| name.display(db, edition).to_string())
        .collect()
}
