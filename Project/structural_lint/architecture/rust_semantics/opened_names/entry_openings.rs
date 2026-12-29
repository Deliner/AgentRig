use super::offered_items::Offered;
use crate::structural_lint::architecture::rust_semantics::{
    meaning::{Unopened, is_entry},
    name_asking::Asker,
};
use base_db::Crate;
use hir_def::{
    ModuleDefId, ModuleId,
    nameres::{DefMap, ModuleOrigin, crate_def_map, diagnostics::DefDiagnosticKind},
    visibility::Visibility,
};
use ide_db::RootDatabase;
use std::{collections::HashSet, path::Path};

struct Stand<'a> {
    module: ModuleId,
    file: &'a Path,
}

pub fn openings(db: &RootDatabase, own: Crate, asker: &mut Asker<'_, '_>) {
    let map = crate_def_map(db, own);
    let stands = map.modules().filter_map(|(module, data)| {
        let file = asker.file(data.origin.file_id()?)?;
        Some(Stand { module, file })
    });
    let (entries, others): (Vec<_>, Vec<_>) = stands.partition(|stand| is_entry(stand.file));
    for entry in &entries {
        let opened = opened(map, entry.module);
        let beside = others
            .iter()
            .filter(|other| other.file.parent() == entry.file.parent());
        'items: for item in beside.flat_map(|other| map[other.module].scope.declarations()) {
            let Some(offered) = Offered::of(db, item) else {
                continue 'items;
            };
            let Some(place) = asker.place(offered.file, offered.range) else {
                continue 'items;
            };
            let told = Unopened {
                place,
                name: offered.name,
                entry: entry.file,
            };
            let open = opened.as_ref().is_none_or(|opened| opened.contains(&item));
            match open {
                true => asker.records().opened.insert(told),
                false => asker.records().offered.insert(told),
            };
        }
    }
}

fn opened(map: &DefMap, entry: ModuleId) -> Option<HashSet<ModuleDefId>> {
    let mut opened = HashSet::new();
    let mut seen = HashSet::new();
    let mut waiting = vec![entry];
    while let Some(module) = waiting.pop() {
        let known = !seen.insert(module);
        if known {
            continue;
        }
        for (_, names) in map[module].scope.entries() {
            let types = names.types.filter(|item| is_public(item.vis));
            let values = names.values.filter(|item| is_public(item.vis));
            let imported = types.filter(|item| item.import.is_some());
            opened.extend(imported.map(|item| item.def));
            let imported = values.filter(|item| item.import.is_some());
            opened.extend(imported.map(|item| item.def));
            waiting.extend(types.and_then(|item| inline(map, item.def)));
        }
    }
    let unresolved = map.diagnostics().iter().any(|told| {
        let DefDiagnosticKind::UnresolvedImport { .. } = told.kind else {
            return false;
        };
        seen.contains(&told.in_module)
    });
    (!unresolved).then_some(opened)
}

fn is_public(visibility: Visibility) -> bool {
    match visibility {
        Visibility::Public => true,
        Visibility::Module(..) | Visibility::PubCrate(_) => false,
    }
}

fn inline(map: &DefMap, item: ModuleDefId) -> Option<ModuleId> {
    let ModuleDefId::ModuleId(module) = item else {
        return None;
    };
    let mut own = map.modules().filter(|(own, _)| *own == module);
    let (module, data) = own.next()?;
    match data.origin {
        ModuleOrigin::Inline { .. } => Some(module),
        ModuleOrigin::CrateRoot { .. }
        | ModuleOrigin::File { .. }
        | ModuleOrigin::BlockExpr { .. } => None,
    }
}
