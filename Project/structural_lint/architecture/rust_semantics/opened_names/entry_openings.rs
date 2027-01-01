use super::offered_items::Offered;
use crate::structural_lint::architecture::rust_semantics::{
    meaning::{Unopened, is_entry},
    name_asking::{Asker, Given},
    name_resolution::Told,
};
use base_db::{Crate, all_crates};
use hir_def::{
    ModuleDefId, ModuleId,
    nameres::{DefMap, ModuleOrigin, crate_def_map, diagnostics::DefDiagnosticKind},
    per_ns::{Namespace, PerNs},
    visibility::Visibility,
};
use ide_db::RootDatabase;
use std::{collections::HashSet, path::Path};

struct Stand<'a> {
    module: ModuleId,
    file: &'a Path,
}

struct Imported {
    space: Namespace,
    definition: ModuleDefId,
    visibility: Visibility,
}

pub fn openings(db: &RootDatabase, own: Crate, asker: &mut Asker<'_, '_>) {
    let map = crate_def_map(db, own);
    let crates = all_crates(db);
    let stranger = crates.iter().find(|other| **other != own);
    let stranger = stranger.map(|other| crate_def_map(db, *other).root_module_id());
    let stands = map.modules().filter_map(|(module, data)| {
        let file = asker.file(data.origin.file_id()?)?;
        Some(Stand { module, file })
    });
    let (entries, others): (Vec<_>, Vec<_>) = stands.partition(|stand| is_entry(stand.file));
    for entry in &entries {
        let opened = opened(map, entry.module, stranger, asker);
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

fn opened(
    map: &DefMap,
    entry: ModuleId,
    stranger: Option<ModuleId>,
    asker: &mut Asker<'_, '_>,
) -> Option<HashSet<ModuleDefId>> {
    let mut opened = HashSet::new();
    let mut seen = HashSet::new();
    let mut waiting = vec![entry];
    while let Some(module) = waiting.pop() {
        let known = !seen.insert(module);
        if known {
            continue;
        }
        opened.extend(asker.unlisted(module));
        for (name, names) in map[module].scope.entries() {
            for imported in imported(names) {
                let space = imported.space;
                let told = stranger.map(|reader| {
                    asker.given_to(&Given {
                        reader,
                        module,
                        name,
                        space,
                    })
                });
                let public = is_public(imported.visibility);
                opened.extend(match told {
                    Some(Told::Item(item)) => Some(item),
                    Some(Told::Nothing) => None,
                    Some(Told::Unsurely) | None => public.then_some(imported.definition),
                });
            }
            let types = names.types.filter(|item| is_public(item.vis));
            waiting.extend(types.and_then(|item| inline(map, item.def)));
        }
    }
    (!has_an_unresolved_line(map, &seen)).then_some(opened)
}

fn has_an_unresolved_line(map: &DefMap, modules: &HashSet<ModuleId>) -> bool {
    map.diagnostics().iter().any(|told| {
        let DefDiagnosticKind::UnresolvedImport { .. } = told.kind else {
            return false;
        };
        modules.contains(&told.in_module)
    })
}

fn imported(names: PerNs) -> impl Iterator<Item = Imported> {
    let types = names.types.filter(|item| item.import.is_some());
    let types = types.map(|item| Imported {
        space: Namespace::Types,
        definition: item.def,
        visibility: item.vis,
    });
    let values = names.values.filter(|item| item.import.is_some());
    let values = values.map(|item| Imported {
        space: Namespace::Values,
        definition: item.def,
        visibility: item.vis,
    });
    types.into_iter().chain(values)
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
