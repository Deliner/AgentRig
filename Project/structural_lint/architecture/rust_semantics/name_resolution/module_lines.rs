use super::import_line::ImportLine;
use crate::structural_lint::architecture::rust_semantics::syntax_reading::{
    applied_attributes, is_built,
};
use hir_def::{Intern, ItemLoc, ModuleId, nameres::ModuleSource};
use hir_expand::{AstId, HirFileId, InFile};
use ide_db::RootDatabase;
use std::{collections::HashMap, rc::Rc};
use syntax::{
    AstNode, SyntaxNode,
    ast::{self, HasAttrs},
};

#[derive(Default)]
pub struct ModuleLines(HashMap<ModuleId, Rc<[ImportLine]>>);

impl ModuleLines {
    pub(super) fn of(&mut self, db: &RootDatabase, module: ModuleId) -> Rc<[ImportLine]> {
        let lines = self.0.entry(module);
        lines
            .or_insert_with(|| written_in(db, module).into())
            .clone()
    }
}

fn written_in(db: &RootDatabase, module: ModuleId) -> Vec<ImportLine> {
    let build = module.krate(db).cfg_options(db);
    let mut all = Vec::new();
    for InFile { file_id, value } in texts(db, module) {
        let identifiers = file_id.ast_id_map(db);
        let written = value.children().filter_map(ast::Use::cast);
        let written = written.filter(|line| {
            let applied = applied_attributes(build, line.attrs());
            is_built(build, &applied)
        });
        for written in written {
            let line = ItemLoc {
                container: module,
                id: AstId::new(file_id, identifiers.ast_id(&written)),
            };
            let line = line.intern(db);
            let trees = written.syntax().descendants();
            let trees = trees.filter_map(ast::UseTree::cast);
            let leaves = trees.filter(|tree| tree.use_tree_list().is_none());
            all.extend(leaves.filter_map(|tree| ImportLine::written(db, line, &tree)));
        }
    }
    all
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
    let made = data.scope.all_macro_calls().map(|call| {
        let file = HirFileId::from(call);
        InFile::new(file, file.parse_or_expand(db))
    });
    own.into_iter().chain(made).collect()
}
