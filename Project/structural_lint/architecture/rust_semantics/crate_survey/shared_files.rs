use crate::structural_lint::architecture::rust_semantics::{
    crate_database::Sources, meaning::Noted,
};
use hir::InFile;
use hir_def::nameres::DefMap;
use std::collections::{BTreeSet, HashMap};

pub(super) fn shared_files<'a>(map: &DefMap, sources: &Sources<'_, 'a>) -> BTreeSet<Noted<'a>> {
    let modules = map.modules().filter_map(|(_, module)| {
        let origin = module.origin;
        Some((origin.file_id()?, origin.declaration()?))
    });
    let modules = Vec::from_iter(modules);
    let mut times: HashMap<_, usize> = HashMap::new();
    for (file, _) in &modules {
        *times.entry(*file).or_default() += 1;
    }
    let shared = modules.iter().filter(|(file, _)| times[file] > 1);
    let told = shared.filter_map(|(file, line)| {
        let module = line.to_node(sources.database);
        let place = sources.module_line(InFile::new(line.file_id, &module))?;
        let file = sources.file(*file)?;
        let file = file.display();
        let text = format!("Rust source is declared by multiple modules: {file}");
        Some(Noted { place, text })
    });
    told.collect()
}
