use super::{
    hidden_names::{MadeNames, unread_text},
    import_line::{Around, ImportLine, Origin},
};
use crate::structural_lint::architecture::rust_semantics::syntax_reading::{
    TextLine, applied_attributes, is_built, text_lines,
};
use hir_def::{ModuleId, item_scope::ImportOrExternCrate, nameres::ModuleSource};
use hir_expand::{HirFileId, InFile, Lookup, MacroCallId};
use ide_db::RootDatabase;
use std::{collections::HashMap, iter::successors, rc::Rc};
use syntax::{
    AstNode, SyntaxNode, TextSize,
    ast::{self, HasAttrs},
};

#[derive(Default)]
pub struct ModuleLines {
    lines: HashMap<ModuleId, Rc<[ImportLine]>>,
    made: HashMap<ModuleId, Rc<MadeNames>>,
    bringing: HashMap<ImportOrExternCrate, Option<Rc<ImportLine>>>,
}

impl ModuleLines {
    pub(super) fn of(&mut self, db: &RootDatabase, module: ModuleId) -> Rc<[ImportLine]> {
        let lines = self.lines.entry(module);
        let lines = lines.or_insert_with(|| {
            let code = written_in(db, module).into_iter();
            code.chain(in_texts(db, module)).collect()
        });
        lines.clone()
    }

    pub(super) fn bringing(
        &mut self,
        db: &RootDatabase,
        import: ImportOrExternCrate,
    ) -> Option<Rc<ImportLine>> {
        let line = self.bringing.entry(import);
        line.or_insert_with(|| ImportLine::of(db, import).map(Rc::new))
            .clone()
    }

    pub(super) fn made(&mut self, db: &RootDatabase, module: ModuleId) -> Rc<MadeNames> {
        let made = self.made.entry(module);
        made.or_insert_with(|| Rc::new(MadeNames::of(db, module)))
            .clone()
    }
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
