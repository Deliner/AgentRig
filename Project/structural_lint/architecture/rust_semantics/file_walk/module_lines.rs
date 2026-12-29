use super::walk::Walk;
use crate::structural_lint::architecture::rust_semantics::meaning::{Link, Place};
use base_db::{Crate, EditionedFileId};
use hir_def::{
    ModuleId,
    nameres::{crate_def_map, diagnostics::DefDiagnosticKind},
};
use hir_expand::AstId;
use syntax::{
    AstNode, SyntaxKind,
    ast::{self, HasName},
};

impl<'a> Walk<'_, 'a> {
    pub fn declared(&mut self, module: ModuleId, file: EditionedFileId) {
        let data = &module.def_map(self.db)[module];
        let line = data.origin.declaration();
        let place = line.and_then(|line| self.module_line(line));
        let declared = place.zip(self.asker.file(file));
        let declared = declared.map(|(place, target)| Link { place, target });
        self.asker.records().meaning.declarations.extend(declared);
    }

    pub fn undeclared(&mut self, own: Crate) {
        for told in crate_def_map(self.db, own).diagnostics() {
            let DefDiagnosticKind::UnresolvedModule { ast, candidates } = &told.kind else {
                continue;
            };
            let name = ast.to_node(self.db).name();
            let name = name.map_or_else(String::new, |name| name.text().to_string());
            let reason = match candidates.as_ref() {
                [only] => format!("module {name}: explicit Rust module source is missing: {only}"),
                _ => format!(
                    "module {name}: expected exactly one module source (name.rs or name/mod.rs), found 0"
                ),
            };
            if let Some(place) = self.module_line(*ast) {
                self.asker.note(place, reason);
            }
        }
    }

    fn module_line(&self, line: AstId<ast::Module>) -> Option<Place<'a>> {
        let node = line.to_node(self.db);
        let mut parts = node.syntax().children_with_tokens();
        let first = parts.find(|part| {
            !matches!(
                part.kind(),
                SyntaxKind::ATTR | SyntaxKind::COMMENT | SyntaxKind::WHITESPACE
            )
        });
        self.asker.place(line.file_id, first?.text_range())
    }
}
