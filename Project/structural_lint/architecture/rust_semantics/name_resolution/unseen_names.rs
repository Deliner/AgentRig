use super::{
    answer::Sure,
    hidden_names::Hidden,
    import_line::ImportLine,
    module_lines::ModuleLines,
    outside_path::{certainty, is_language, module_path, shown},
};
use crate::structural_lint::architecture::rust_semantics::syntax_reading::{
    MacroWords, applied_attributes,
};
use hir_def::{
    ExternCrateId, Lookup, ModuleDefId, ModuleId,
    nameres::{crate_def_map, diagnostics::DefDiagnosticKind},
    per_ns::Namespace,
    resolver::HasResolver,
    src::HasSource,
};
use hir_expand::{mod_path::ModPath, name::Name};
use ide_db::RootDatabase;
use std::{
    collections::{BTreeSet, HashSet},
    iter::successors,
};
use syntax::{
    AstNode,
    ast::{self, HasAttrs},
};

pub(super) enum Brought {
    Nothing,
    ByAMacro,
    FromOutside(Vec<String>),
}

pub(super) struct UnseenNames<'l> {
    lines: &'l mut ModuleLines,
    space: Namespace,
    outside: BTreeSet<Vec<String>>,
    macros: usize,
    asked: HashSet<Asked>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Asked {
    pub module: ModuleId,
    pub asking: ModuleId,
    pub name: Name,
}

pub(super) fn scopes(db: &RootDatabase, asking: ModuleId) -> Vec<ModuleId> {
    successors(Some(asking), |module| module.def_map(db).parent()).collect()
}

impl<'l> UnseenNames<'l> {
    pub fn brought(
        db: &RootDatabase,
        lines: &'l mut ModuleLines,
        all: impl Iterator<Item = Asked>,
        space: Namespace,
    ) -> Brought {
        let mut unseen = Self {
            lines,
            space,
            outside: BTreeSet::new(),
            macros: 0,
            asked: HashSet::new(),
        };
        for asked in all {
            unseen.ask(db, asked);
        }
        let mut outside = unseen.outside.into_iter();
        match (unseen.macros, outside.next(), outside.next()) {
            (0, Some(only), None) => Brought::FromOutside(only),
            (0, _, _) => Brought::Nothing,
            _ => Brought::ByAMacro,
        }
    }

    fn ask(&mut self, db: &RootDatabase, asked: Asked) {
        let known = !self.asked.insert(asked.clone());
        if known {
            return;
        }
        let Asked {
            module,
            asking,
            name,
        } = asked;
        for line in self.lines.of(db, module).iter() {
            let gives = line.may_give(&name) && line.is_open_to(db, asking);
            if gives {
                self.behind(db, line, &name);
            }
        }
        let map = module.def_map(db);
        let sought = Hidden {
            module,
            name: &name,
        };
        let calls = map[module].scope.all_macro_calls();
        let hidden = calls.filter(|call| sought.by(db, *call)).count();
        let unknown = map.diagnostics().iter().filter(|told| {
            let DefDiagnosticKind::UnresolvedMacroCall { path, .. } = &told.kind else {
                return false;
            };
            let begins_with_it =
                path.segments().len() > 1 && path.segments().first() == Some(&name);
            told.in_module == module && !begins_with_it
        });
        let unknown = match self.space {
            Namespace::Macros => 0,
            Namespace::Types | Namespace::Values => unknown.count(),
        };
        self.macros += hidden + unknown;
    }

    fn behind(&mut self, db: &RootDatabase, line: &ImportLine, name: &Name) {
        let path = line.path_to(name, &[]);
        let Some((name, around)) = path.segments().split_last() else {
            return;
        };
        let around = ModPath::from_segments(path.kind, around.iter().cloned());
        let resolver = line.module().resolver(db);
        let named = resolver.resolve_module_path_in_items(db, &around);
        let Some(ModuleDefId::ModuleId(module)) = named.types.map(|item| item.def) else {
            return;
        };
        let name = name.clone();
        match (certainty(db, module.into()), module_path(db, module)) {
            (Sure::Likely, _) => self.macros += 1,
            (Sure::Own | Sure::Outside | Sure::Supposed, Some(mut outside)) => {
                outside.push(shown(name));
                self.outside.insert(outside);
            }
            (Sure::Own | Sure::Outside | Sure::Supposed, None) => {
                let asking = line.module();
                self.ask(
                    db,
                    Asked {
                        module,
                        asking,
                        name,
                    },
                );
            }
        }
    }
}

pub(super) fn from_used_crates(db: &RootDatabase, asked: &Asked, space: Namespace) -> Brought {
    let macros = match space {
        Namespace::Macros => true,
        Namespace::Types | Namespace::Values => false,
    };
    let map = crate_def_map(db, asked.module.krate(db));
    let lines = map[map.root_module_id()].scope.extern_crate_decls();
    let lines = lines.filter(|line| macros && gives_macro(db, *line, &asked.name));
    let crates = lines.filter_map(|line| hir::ExternCrateDecl::from(line).resolved_crate(db));
    let roots = crates.map(|owner| ModuleId::from(owner.root_module(db)));
    let foreign = roots.filter(|root| !is_language(db, root.krate(db)));
    let mut paths = foreign.filter_map(|root| module_path(db, root));
    match (paths.next(), paths.next()) {
        (None, _) => Brought::Nothing,
        (Some(mut only), None) => {
            only.push(shown(asked.name.clone()));
            Brought::FromOutside(only)
        }
        (Some(_), Some(_)) => Brought::ByAMacro,
    }
}

fn gives_macro(db: &RootDatabase, line: ExternCrateId, name: &Name) -> bool {
    let line = line.lookup(db);
    let build = line.container.krate(db).cfg_options(db);
    let applied = applied_attributes(build, line.source(db).value.attrs());
    applied.iter().any(|meta| match meta {
        ast::Meta::PathMeta(meta) => meta.syntax().text() == "macro_use",
        ast::Meta::TokenTreeMeta(meta) => {
            let named = meta
                .path()
                .is_some_and(|path| path.syntax().text() == "macro_use");
            let listed = meta
                .token_tree()
                .is_some_and(|tokens| MacroWords::of(tokens.syntax()).list(&shown(name.clone())));
            named && listed
        }
        ast::Meta::CfgAttrMeta(_)
        | ast::Meta::CfgMeta(_)
        | ast::Meta::KeyValueMeta(_)
        | ast::Meta::UnsafeMeta(_) => false,
    })
}
