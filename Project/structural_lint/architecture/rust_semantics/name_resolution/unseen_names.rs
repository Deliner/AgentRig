use super::{
    answer::Sure,
    import_line::{ImportLine, listed_items},
    module_lines::{ModuleLines, WrittenLines},
    outside_path::{certainty, is_language, is_outside, module_path, shown},
};
use crate::structural_lint::architecture::rust_semantics::syntax_reading::{
    MacroWords, applied_attributes,
};
use hir_def::{
    ExternCrateId, Lookup, MacroId, ModuleDefId, ModuleId,
    nameres::{ModuleSource, crate_def_map, diagnostics::DefDiagnosticKind},
    per_ns::Namespace,
    resolver::{HasResolver, Resolver},
    src::HasSource,
};
use hir_expand::{
    MacroCallKind, MacroKind,
    mod_path::{ModPath, PathKind},
    name::Name,
};
use ide_db::RootDatabase;
use std::{
    collections::{BTreeSet, HashSet},
    iter::successors,
};
use syntax::{
    AstNode,
    ast::{self, HasAttrs},
};

const NOT_IN_CORE: [&str; 13] = [
    "Box",
    "String",
    "ToOwned",
    "ToString",
    "Vec",
    "dbg",
    "eprint",
    "eprintln",
    "format",
    "print",
    "println",
    "thread_local",
    "vec",
];

pub(super) enum Brought {
    Nothing,
    ByAMacro,
    FromOutside(Vec<String>),
}

pub(super) struct UnseenNames<'l> {
    lines: &'l mut ModuleLines,
    outside: BTreeSet<Vec<String>>,
    macros: usize,
    asked: HashSet<Asked>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Asked {
    pub module: ModuleId,
    pub asking: ModuleId,
    pub name: Name,
    pub space: Namespace,
}

pub(super) fn scopes(db: &RootDatabase, asking: ModuleId) -> Vec<ModuleId> {
    successors(Some(asking), |module| module.def_map(db).parent()).collect()
}

impl<'l> UnseenNames<'l> {
    pub fn brought(
        db: &RootDatabase,
        lines: &'l mut ModuleLines,
        all: impl Iterator<Item = Asked>,
    ) -> Brought {
        let mut unseen = Self {
            lines,
            outside: BTreeSet::new(),
            macros: 0,
            asked: HashSet::new(),
        };
        for asked in all {
            unseen.ask(db, asked, &[]);
        }
        let mut outside = unseen.outside.into_iter();
        match (unseen.macros, outside.next(), outside.next()) {
            (0, Some(only), None) => Brought::FromOutside(only),
            (0, _, _) => Brought::Nothing,
            _ => Brought::ByAMacro,
        }
    }

    fn ask(&mut self, db: &RootDatabase, asked: Asked, rest: &[Name]) {
        let known = !self.asked.insert(asked.clone());
        if known {
            return;
        }
        let Asked {
            module,
            asking,
            name,
            space,
        } = asked;
        for line in self.lines.of(db, module).giving(&name, space) {
            let gives = line.is_open_to(db, asking);
            if gives {
                let path = line.path_to(&name, rest);
                self.behind(db, line, &path, space);
            }
        }
        let map = module.def_map(db);
        let hidden = usize::from(self.lines.made(db, module).may_hold(&name, space));
        let lines = self.lines.of(db, module);
        let unknown = map.diagnostics().iter().filter(|told| {
            let DefDiagnosticKind::UnresolvedMacroCall {
                path,
                ast: MacroCallKind::FnLike { .. },
            } = &told.kind
            else {
                return false;
            };
            told.in_module == module && !needs(&lines, path, &name)
        });
        let unknown = match space {
            Namespace::Macros => 0,
            Namespace::Types | Namespace::Values => unknown.count(),
        };
        self.macros += hidden + unknown;
    }

    fn behind(&mut self, db: &RootDatabase, line: &ImportLine, path: &ModPath, last: Namespace) {
        let Reached::Module { module, left } = reached(db, line.module(), path) else {
            return;
        };
        let Some((name, rest)) = left.split_first() else {
            return;
        };
        match (certainty(db, module.into()), module_path(db, module)) {
            (Sure::Likely, _) => self.macros += 1,
            (Sure::Own | Sure::Outside | Sure::Supposed, Some(mut outside)) => {
                outside.extend(left.iter().cloned().map(shown));
                self.outside.insert(outside);
            }
            (Sure::Own | Sure::Outside | Sure::Supposed, None) => {
                let asked = Asked {
                    module,
                    asking: line.module(),
                    name: name.clone(),
                    space: match rest {
                        [] => last,
                        [_, ..] => Namespace::Types,
                    },
                };
                self.ask(db, asked, rest);
            }
        }
    }
}

fn needs(lines: &WrittenLines, called: &ModPath, name: &Name) -> bool {
    match called.segments() {
        [] => false,
        [only] => {
            let mut taking = lines.giving(only, Namespace::Macros);
            taking.any(|line| line.begins_with(name))
        }
        [first, _, ..] => first == name,
    }
}

enum Reached<'p> {
    Module { module: ModuleId, left: &'p [Name] },
    OwnItem,
    Nothing,
}

fn reached<'p>(db: &RootDatabase, asking: ModuleId, path: &'p ModPath) -> Reached<'p> {
    let resolver = asking.resolver(db);
    let names = path.segments();
    let bare = match path.kind {
        PathKind::Plain => Some(asking),
        PathKind::Abs => None,
        PathKind::Super(_) | PathKind::Crate | PathKind::DollarCrate(_) => {
            module_at(db, &resolver, &ModPath::from_segments(path.kind, []))
        }
    };
    let mut reached = bare.map_or(Reached::Nothing, |module| Reached::Module {
        module,
        left: names,
    });
    for length in 1..names.len() {
        let (around, left) = names.split_at(length);
        let around = ModPath::from_segments(path.kind, around.iter().cloned());
        let Some(item) = type_at(db, &resolver, &around) else {
            break;
        };
        match (item, certainty(db, item)) {
            (ModuleDefId::ModuleId(module), _) => reached = Reached::Module { module, left },
            (_, Sure::Own) => reached = Reached::OwnItem,
            (_, Sure::Outside | Sure::Likely | Sure::Supposed) => {}
        }
    }
    reached
}

fn type_at(db: &RootDatabase, resolver: &Resolver<'_>, path: &ModPath) -> Option<ModuleDefId> {
    let named = listed_items(db, resolver, path);
    named.types.map(|item| item.def)
}

fn module_at(db: &RootDatabase, resolver: &Resolver<'_>, path: &ModPath) -> Option<ModuleId> {
    match type_at(db, resolver, path) {
        Some(ModuleDefId::ModuleId(module)) => Some(module),
        Some(_) | None => None,
    }
}

pub(super) fn leads_inside(db: &RootDatabase, line: &ImportLine, name: &Name) -> bool {
    let path = line.path_to(name, &[]);
    match reached(db, line.module(), &path) {
        Reached::Module { module, .. } => !is_outside(db, module.krate(db)),
        Reached::OwnItem => true,
        Reached::Nothing => false,
    }
}

pub(super) fn is_a_macro_of_a_text(
    db: &RootDatabase,
    lines: &mut ModuleLines,
    asked: &Asked,
) -> bool {
    let called = is_of_macros(asked.space);
    let own = asked.module.krate(db);
    let mut around = scopes(db, asked.module).into_iter();
    let mut made = || {
        let in_the_crate = lines.text_makes_a_macro(db, own, &asked.name);
        in_the_crate || around.any(|module| lines.made(db, module).give_a_macro(&asked.name))
    };
    called && made()
}

fn is_of_macros(space: Namespace) -> bool {
    match space {
        Namespace::Macros => true,
        Namespace::Types | Namespace::Values => false,
    }
}

pub(super) fn from_used_crates(db: &RootDatabase, asked: &Asked) -> Brought {
    let macros = is_of_macros(asked.space);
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

pub(super) fn needs_a_prelude(db: &RootDatabase, given: ModuleDefId) -> bool {
    match given {
        ModuleDefId::ModuleId(_) => false,
        ModuleDefId::MacroId(made) => !is_of_the_compiler(db, made),
        ModuleDefId::FunctionId(_)
        | ModuleDefId::AdtId(_)
        | ModuleDefId::EnumVariantId(_)
        | ModuleDefId::ConstId(_)
        | ModuleDefId::StaticId(_)
        | ModuleDefId::TraitId(_)
        | ModuleDefId::TypeAliasId(_)
        | ModuleDefId::BuiltinType(_) => true,
    }
}

pub(super) fn prelude_lacks(
    db: &RootDatabase,
    lines: &mut ModuleLines,
    asking: ModuleId,
    name: &Name,
) -> bool {
    let needs_std = NOT_IN_CORE.contains(&name.as_str());
    let without_std = needs_std && asking.def_map(db).is_no_std();
    without_std || has_no_prelude(db, lines, asking)
}

fn is_of_the_compiler(db: &RootDatabase, made: MacroId) -> bool {
    match hir::Macro::from(made).kind(db) {
        MacroKind::AttrBuiltIn | MacroKind::DeclarativeBuiltIn | MacroKind::DeriveBuiltIn => true,
        MacroKind::Attr | MacroKind::Declarative | MacroKind::Derive | MacroKind::ProcMacro => {
            false
        }
    }
}

fn has_no_prelude(db: &RootDatabase, lines: &mut ModuleLines, asking: ModuleId) -> bool {
    if let Some(known) = lines.without_prelude.get(&asking) {
        return *known;
    }
    let around = asking.def_map(db).containing_module(asking);
    let refused = refuses_the_prelude(db, asking)
        || around.is_some_and(|around| has_no_prelude(db, lines, around));
    lines.without_prelude.insert(asking, refused);
    refused
}

fn refuses_the_prelude(db: &RootDatabase, module: ModuleId) -> bool {
    let build = module.krate(db).cfg_options(db);
    let data = &module.def_map(db)[module];
    let inside = match data.definition_source(db).value {
        ModuleSource::SourceFile(file) => Vec::from_iter(file.attrs()),
        ModuleSource::Module(module) => Vec::from_iter(module.attrs()),
        ModuleSource::BlockExpr(_) => Vec::new(),
    };
    let declared = data.declaration_source(db);
    let declared = declared.into_iter().flat_map(|module| module.value.attrs());
    let applied = applied_attributes(build, inside.into_iter().chain(declared));
    applied
        .iter()
        .any(|meta| meta.syntax().text() == "no_implicit_prelude")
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
            let listed = meta.token_tree().is_some_and(|tokens| {
                let words = MacroWords::of(tokens.syntax());
                words.listed().any(|listed| listed == name.as_str())
            });
            named && listed
        }
        ast::Meta::CfgAttrMeta(_)
        | ast::Meta::CfgMeta(_)
        | ast::Meta::KeyValueMeta(_)
        | ast::Meta::UnsafeMeta(_) => false,
    })
}
