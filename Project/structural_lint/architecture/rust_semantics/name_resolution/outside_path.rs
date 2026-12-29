use super::answer::Sure;
use crate::structural_lint::architecture::rust_semantics::crate_database::shown_owner;
use base_db::{Crate, CrateOrigin};
use hir_def::{FunctionId, HasModule, Lookup, MacroId, ModuleDefId, ModuleId};
use hir_expand::name::Name;
use ide_db::RootDatabase;

pub(super) fn is_outside(db: &RootDatabase, krate: Crate) -> bool {
    match &krate.data(db).origin {
        CrateOrigin::Lang(_) | CrateOrigin::Library { .. } => true,
        CrateOrigin::Local { .. } | CrateOrigin::Rustc { .. } => false,
    }
}

pub(super) fn is_language(db: &RootDatabase, krate: Crate) -> bool {
    match krate.data(db).origin {
        CrateOrigin::Lang(_) => true,
        CrateOrigin::Library { .. } | CrateOrigin::Local { .. } | CrateOrigin::Rustc { .. } => {
            false
        }
    }
}

pub(super) fn certainty(db: &RootDatabase, definition: ModuleDefId) -> Sure {
    let module = definition.module(db);
    let outside = module.is_some_and(|module| is_outside(db, module.krate(db)));
    match (outside, definition) {
        (false, _) => Sure::Own,
        (true, ModuleDefId::ModuleId(module)) if is_guessed(db, module) => Sure::Likely,
        (true, _) => Sure::Outside,
    }
}

fn is_guessed(db: &RootDatabase, module: ModuleId) -> bool {
    let empty = module.def_map(db)[module].scope.entries().next().is_none();
    empty && twin_function(db, module).is_some()
}

fn twin_function(db: &RootDatabase, module: ModuleId) -> Option<FunctionId> {
    let map = module.def_map(db);
    let around = map[module].parent?;
    let name = hir::Module::from(module).name(db)?;
    let ModuleDefId::FunctionId(twin) = map[around].scope.get(&name).values?.def else {
        return None;
    };
    Some(twin)
}

pub(super) fn module_path(db: &RootDatabase, module: ModuleId) -> Option<Vec<String>> {
    let outside = is_outside(db, module.krate(db));
    whole_path(db, outside.then_some(module)?)
}

fn whole_path(db: &RootDatabase, module: ModuleId) -> Option<Vec<String>> {
    let owner = hir::Module::from(module).krate(db);
    let owner = owner.display_name(db)?.to_string();
    let owner = [shown_owner(&owner).to_owned()];
    Some(owner.into_iter().chain(names_to(db, module)).collect())
}

pub fn names_to(db: &RootDatabase, module: ModuleId) -> Vec<String> {
    let mut around = hir::Module::from(module).path_to_root(db);
    around.reverse();
    let names = around.into_iter().filter_map(|module| module.name(db));
    names.map(shown).collect()
}

pub(super) fn outside_path(
    db: &RootDatabase,
    asking: ModuleId,
    definition: ModuleDefId,
    rest: &[Name],
) -> Option<Vec<String>> {
    let module = definition.module(db);
    let module = module.filter(|module| module.krate(db) != asking.krate(db))?;
    let mut path = whole_path(db, module)?;
    if let ModuleDefId::EnumVariantId(variant) = definition {
        let around = hir::Enum::from(variant.lookup(db).parent);
        path.push(shown(around.name(db)));
    }
    let itself = definition == ModuleDefId::ModuleId(module);
    let own = match itself {
        true => None,
        false => hir::ModuleDef::from(definition).name(db),
    };
    path.extend(own.into_iter().chain(rest.iter().cloned()).map(shown));
    Some(path)
}

pub(super) fn own_procedure(db: &RootDatabase, definition: ModuleDefId) -> Option<String> {
    let ModuleDefId::MacroId(called @ MacroId::ProcMacroId(_)) = definition else {
        return None;
    };
    let called = hir::Macro::from(called);
    let owner = called.module(db).krate(db);
    let foreign = is_outside(db, owner.into());
    if foreign {
        return None;
    }
    let owner = owner.display_name(db)?;
    let name = called.name(db);
    Some(format!("{owner}::{name}", name = shown(name)))
}

pub(super) fn shown(name: Name) -> String {
    name.as_str().to_owned()
}
