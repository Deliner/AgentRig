use super::{
    answer::{Answer, OpenedPath, Sure},
    import_line::{ImportLine, listed_items},
};
use crate::structural_lint::architecture::rust_semantics::crate_database::{EVERYTHING, STANDARD};
use base_db::{Crate, CrateOrigin};
use hir_def::{FunctionId, HasModule, Lookup, MacroId, ModuleDefId, ModuleId, resolver::Resolver};
use hir_expand::{
    mod_path::{ModPath, PathKind},
    name::Name,
};
use ide_db::RootDatabase;
use std::iter::once;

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

pub fn is_written_by_the_language(db: &RootDatabase, path: &ModPath) -> bool {
    match path.kind {
        PathKind::DollarCrate(owner) => is_language(db, owner),
        PathKind::Plain | PathKind::Super(_) | PathKind::Crate | PathKind::Abs => false,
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
    let twin = twin_function(db, module).is_some();
    twin && module.def_map(db)[module].scope.entries().next().is_none()
}

pub fn guessed_place(
    db: &RootDatabase,
    resolver: &Resolver<'_>,
    path: &ModPath,
) -> Option<Vec<String>> {
    let opened = listed_items(db, resolver, path).types?.def;
    let ModuleDefId::ModuleId(module) = opened else {
        return None;
    };
    let guessed = module_path(db, module).filter(|_| is_guessed(db, module));
    guessed.map(|path| path.into_iter().chain([EVERYTHING.to_owned()]).collect())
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
    let owner = match is_language(db, module.krate(db)) {
        true => STANDARD.to_owned(),
        false => crate_name(db, module)?,
    };
    Some(once(owner).chain(names_to(db, module)).collect())
}

fn crate_name(db: &RootDatabase, module: ModuleId) -> Option<String> {
    let owner = hir::Module::from(module).krate(db);
    Some(owner.display_name(db)?.to_string())
}

pub(super) fn entered_crate(db: &RootDatabase, module: ModuleId) -> Option<String> {
    let is_a_root = module.containing_module(db).is_none();
    let entered = is_a_root && is_outside(db, module.krate(db));
    entered.then(|| crate_name(db, module)).flatten()
}

fn names_to(db: &RootDatabase, module: ModuleId) -> Vec<String> {
    let mut around = hir::Module::from(module).path_to_root(db);
    around.reverse();
    let names = around.into_iter().filter_map(|module| module.name(db));
    names.map(shown).collect()
}

pub(super) fn outside_path(
    db: &RootDatabase,
    judge: Crate,
    definition: ModuleDefId,
    rest: &[Name],
) -> Option<Vec<String>> {
    let module = definition.module(db);
    let module = module.filter(|module| module.krate(db) != judge)?;
    let mut path = whole_path(db, naming(db, definition, module))?;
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

fn naming(db: &RootDatabase, definition: ModuleDefId, declaring: ModuleId) -> ModuleId {
    let ModuleDefId::MacroId(made) = definition else {
        return declaring;
    };
    let exported = match made {
        MacroId::MacroRulesId(_) => !is_outside(db, declaring.krate(db)),
        MacroId::Macro2Id(_) | MacroId::ProcMacroId(_) => false,
    };
    match exported {
        true => hir::Module::from(declaring).crate_root(db).into(),
        false => declaring,
    }
}

pub(super) fn opened_path(
    db: &RootDatabase,
    facade: ModuleId,
    names: impl Iterator<Item = Name>,
) -> Option<Vec<String>> {
    let mut path = whole_path(db, facade)?;
    path.extend(names.map(shown));
    Some(path)
}

pub fn named_by(db: &RootDatabase, line: &ImportLine, answer: &Answer, behind: usize) -> usize {
    let path = answer.outside.first();
    let named = path.and_then(|path| named_within(db, line, path));
    named.unwrap_or_else(|| answer.outside_length().saturating_sub(behind))
}

pub fn told_by_a_wildcard(
    db: &RootDatabase,
    line: &ImportLine,
    opened: OpenedPath<'_>,
    behind: usize,
) -> usize {
    let OpenedPath { path, left } = opened;
    match left >= behind {
        true => path.len().saturating_sub(behind),
        false => named_within(db, line, path).unwrap_or(0),
    }
}

fn named_within(db: &RootDatabase, line: &ImportLine, path: &[String]) -> Option<usize> {
    let opened = line.is_wildcard().then(|| line.listed(db)).flatten()?;
    let opened = outside_path(db, line.module().krate(db), opened, &[])?;
    let pairs = opened.iter().zip(path);
    Some(pairs.take_while(|(opened, named)| opened == named).count())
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
