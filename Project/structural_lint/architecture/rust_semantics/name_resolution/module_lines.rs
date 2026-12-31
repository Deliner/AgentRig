use super::{
    hidden_names::{MadeNames, unread_text},
    import_line::{Around, ImportLine, LinePlace, Origin},
};
use crate::structural_lint::architecture::rust_semantics::syntax_reading::{
    TextLine, applied_attributes, is_built, text_lines,
};
use base_db::Crate;
use hir::{Adt, AssocItem, Impl, ModuleDef, Type};
use hir_def::{
    ModuleId, UseId,
    item_scope::{GlobId, ImportId, ImportOrExternCrate},
    nameres::{ModuleSource, crate_def_map},
    per_ns::Namespace,
    src::HasChildSource,
};
use hir_expand::{HirFileId, InFile, Lookup, MacroCallId, name::Name};
use ide_db::RootDatabase;
use std::{
    collections::{HashMap, HashSet},
    iter::successors,
    rc::Rc,
};
use syntax::{
    AstNode, SyntaxNode, TextSize,
    ast::{self, HasAttrs},
};

pub struct WrittenLines {
    all: Vec<ImportLine>,
    named: HashMap<Name, Vec<usize>>,
    wildcards: Vec<usize>,
}

impl WrittenLines {
    fn new(all: Vec<ImportLine>) -> Self {
        let mut named: HashMap<Name, Vec<usize>> = HashMap::new();
        let mut wildcards = Vec::new();
        for (at, line) in all.iter().enumerate() {
            if let Some(name) = line.own_name() {
                named.entry(name.clone()).or_default().push(at);
            }
            let wildcard = line.is_wildcard();
            if wildcard {
                wildcards.push(at);
            }
        }
        Self {
            all,
            named,
            wildcards,
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &ImportLine> {
        self.all.iter()
    }

    pub fn wildcards(&self) -> impl Iterator<Item = &ImportLine> {
        self.wildcards.iter().filter_map(|at| self.all.get(*at))
    }

    pub fn giving(&self, name: &Name, space: Namespace) -> impl Iterator<Item = &ImportLine> {
        let named = self.named.get(name).into_iter().flatten();
        let places = named.chain(&self.wildcards);
        let lines = places.filter_map(|at| self.all.get(*at));
        lines.filter(move |line| line.may_give(name, space))
    }
}

#[derive(Default)]
pub struct ModuleLines {
    lines: HashMap<ModuleId, Rc<WrittenLines>>,
    made: HashMap<ModuleId, Rc<MadeNames>>,
    bringing: HashMap<ImportId, Option<Rc<ImportLine>>>,
    macros: HashMap<Crate, HashSet<String>>,
    pub(super) opened: HashMap<Opening, Option<ModuleId>>,
    pub(super) silent: HashMap<Unheard, bool>,
    pub(super) without_prelude: HashMap<ModuleId, bool>,
    own_items: HashMap<Adt, Rc<OwnItems>>,
    declared: HashMap<ModuleId, Rc<DeclaredItems>>,
}

pub type DeclaredItems = HashMap<Name, Vec<ModuleDef>>;

type OwnItems = HashMap<Name, Vec<OwnItem>>;

#[derive(Clone, Copy)]
pub(super) struct OwnItem {
    pub block: Impl,
    pub item: AssocItem,
}

#[derive(PartialEq, Eq, Hash)]
pub(super) struct Unheard {
    pub module: ModuleId,
    pub name: Name,
    pub space: Namespace,
}

#[derive(PartialEq, Eq, Hash)]
pub(super) struct Opening {
    pub module: ModuleId,
    pub line: LinePlace,
}

impl ModuleLines {
    pub fn of(&mut self, db: &RootDatabase, module: ModuleId) -> Rc<WrittenLines> {
        let lines = self.lines.entry(module);
        let lines = lines.or_insert_with(|| {
            let code = written_in(db, module).into_iter();
            let all = Vec::from_iter(code.chain(in_texts(db, module)));
            Rc::new(WrittenLines::new(all))
        });
        lines.clone()
    }

    pub(super) fn bringing(
        &mut self,
        db: &RootDatabase,
        import: ImportOrExternCrate,
    ) -> Option<Rc<ImportLine>> {
        let import = match import {
            ImportOrExternCrate::Glob(GlobId { use_, idx }) => ImportId { use_, idx },
            ImportOrExternCrate::Import(import) => import,
            ImportOrExternCrate::ExternCrate(_) => return None,
        };
        let unread = !self.bringing.contains_key(&import);
        if unread {
            self.bringing.extend(each_of(db, import.use_));
        }
        self.bringing.get(&import).cloned().flatten()
    }

    pub(super) fn made(&mut self, db: &RootDatabase, module: ModuleId) -> Rc<MadeNames> {
        let made = self.made.entry(module);
        made.or_insert_with(|| Rc::new(MadeNames::of(db, module)))
            .clone()
    }

    pub fn declared(&mut self, db: &RootDatabase, module: ModuleId) -> Rc<DeclaredItems> {
        let declared = self.declared.entry(module);
        let declared = declared.or_insert_with(|| {
            let mut named = DeclaredItems::new();
            for item in module.def_map(db)[module].scope.declarations() {
                let item = ModuleDef::from(item);
                if let Some(name) = item.name(db) {
                    named.entry(name).or_default().push(item);
                }
            }
            Rc::new(named)
        });
        declared.clone()
    }

    pub(super) fn own_items(&mut self, db: &RootDatabase, subject: &Type<'_>) -> Rc<OwnItems> {
        let Some(declared) = subject.as_adt() else {
            return Rc::new(own_items(db, subject));
        };
        let known = self.own_items.entry(declared);
        known
            .or_insert_with(|| Rc::new(own_items(db, subject)))
            .clone()
    }

    pub(super) fn text_makes_a_macro(
        &mut self,
        db: &RootDatabase,
        own: Crate,
        name: &Name,
    ) -> bool {
        let unread = !self.macros.contains_key(&own);
        if unread {
            let modules = crate_def_map(db, own).modules();
            let made = modules.map(|(module, _)| self.made(db, module));
            let made = Vec::from_iter(made);
            let macros = made.iter().flat_map(|made| made.macros());
            self.macros.insert(own, macros.cloned().collect());
        }
        let macros = self.macros.get(&own);
        macros.is_some_and(|macros| macros.contains(name.as_str()))
    }
}

fn own_items(db: &RootDatabase, subject: &Type<'_>) -> OwnItems {
    let mut own = OwnItems::new();
    let blocks = Impl::all_for_type(db, subject.clone()).into_iter();
    for block in blocks.filter(|block| block.trait_(db).is_none()) {
        for item in block.items(db) {
            if let Some(name) = item.name(db) {
                own.entry(name).or_default().push(OwnItem { block, item });
            }
        }
    }
    own
}

fn each_of(db: &RootDatabase, line: UseId) -> HashMap<ImportId, Option<Rc<ImportLine>>> {
    let InFile { file_id, value } = line.child_source(db);
    let around = Around {
        module: line.lookup(db).container,
        file: file_id,
        origin: Origin::Code,
        written: &|range| range,
    };
    let each = value.iter().map(|(idx, tree)| {
        let written = ImportLine::written(db, &around, tree);
        (ImportId { use_: line, idx }, written.map(Rc::new))
    });
    each.collect()
}

fn written_in(db: &RootDatabase, module: ModuleId) -> Vec<ImportLine> {
    let build = module.krate(db).cfg_options(db);
    let mut all = Vec::new();
    for InFile { file_id, value } in texts(db, module) {
        let around = Around {
            module,
            file: file_id,
            origin: Origin::Code,
            written: &|range| range,
        };
        let written = value.children().filter_map(ast::Use::cast);
        let written = written.filter(|line| {
            let applied = applied_attributes(build, line.attrs());
            is_built(build, &applied)
        });
        for written in written {
            all.extend(leaves(&written).filter_map(|tree| ImportLine::written(db, &around, &tree)));
        }
    }
    all
}

fn calls_in_order(db: &RootDatabase, module: ModuleId) -> Vec<MacroCallId> {
    let calls = module.def_map(db)[module].scope.all_macro_calls();
    let mut calls = Vec::from_iter(calls);
    calls.sort_by_cached_key(|call| written_at(db, *call));
    calls
}

fn written_at(db: &RootDatabase, call: MacroCallId) -> Vec<TextSize> {
    let around = successors(Some(call), |call| call.parent(db).macro_file());
    let starts = around.map(|call| {
        let kind = &call.lookup(db).kind;
        let written = InFile::new(kind.file_id(), kind.erased_ast_id());
        written.to_range(db).start()
    });
    let mut starts = Vec::from_iter(starts);
    starts.reverse();
    starts
}

fn in_texts(db: &RootDatabase, module: ModuleId) -> Vec<ImportLine> {
    let calls = calls_in_order(db, module).into_iter();
    let texts = calls.filter_map(|call| unread_text(db, call));
    let lines = texts.flat_map(|text| {
        let lines = text.map(|text| text_lines(&text));
        lines_of_text(db, module, lines)
    });
    lines.collect()
}

pub fn lines_of_text(
    db: &RootDatabase,
    module: ModuleId,
    lines: InFile<Vec<TextLine>>,
) -> Vec<ImportLine> {
    let InFile {
        file_id: file,
        value: lines,
    } = lines;
    let mut all = Vec::new();
    for line in lines {
        let around = Around {
            module,
            file,
            origin: Origin::TextOfAMacro,
            written: &|range| line.written(range),
        };
        let leaves = leaves(line.line());
        all.extend(leaves.filter_map(|tree| ImportLine::written(db, &around, &tree)));
    }
    all
}

fn leaves(line: &ast::Use) -> impl Iterator<Item = ast::UseTree> + use<> {
    let trees = line.syntax().descendants();
    let trees = trees.filter_map(ast::UseTree::cast);
    trees.filter(|tree| tree.use_tree_list().is_none())
}

fn texts(db: &RootDatabase, module: ModuleId) -> Vec<InFile<SyntaxNode>> {
    let data = &module.def_map(db)[module];
    let InFile { file_id, value } = data.definition_source(db);
    let own = match value {
        ModuleSource::SourceFile(file) => Some(file.syntax().clone()),
        ModuleSource::Module(module) => module.item_list().map(|items| items.syntax().clone()),
        ModuleSource::BlockExpr(block) => block.stmt_list().map(|items| items.syntax().clone()),
    };
    let own = own.map(|own| InFile::new(file_id, own));
    let made = calls_in_order(db, module).into_iter().map(|call| {
        let file = HirFileId::from(call);
        InFile::new(file, file.parse_or_expand(db))
    });
    own.into_iter().chain(made).collect()
}
