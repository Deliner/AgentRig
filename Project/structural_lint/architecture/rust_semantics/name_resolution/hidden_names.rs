use super::outside_path::{is_language, is_outside, shown};
use crate::structural_lint::architecture::rust_semantics::{
    crate_database::only_named, syntax_reading::MacroWords,
};
use hir_def::ModuleId;
use hir_expand::{Lookup, MacroCallId, MacroCallKind, MacroDefId, MacroDefKind, name::Name};
use ide_db::RootDatabase;
use syntax::{AstNode, ast};

pub fn made_up(db: &RootDatabase, called: MacroDefId) -> bool {
    match called.kind {
        MacroDefKind::Declarative(written, _) if is_outside(db, called.krate) => {
            match written.to_node(db) {
                ast::Macro::MacroDef(definition) => only_named(&definition),
                ast::Macro::MacroRules(_) => false,
            }
        }
        MacroDefKind::Declarative(..)
        | MacroDefKind::BuiltIn(..)
        | MacroDefKind::BuiltInAttr(..)
        | MacroDefKind::BuiltInDerive(..)
        | MacroDefKind::BuiltInEager(..)
        | MacroDefKind::UnimplementedBuiltIn(_)
        | MacroDefKind::ProcMacro(..) => false,
    }
}

pub(super) struct Hidden<'n> {
    pub module: ModuleId,
    pub name: &'n Name,
}

impl Hidden<'_> {
    pub fn by(&self, db: &RootDatabase, call: MacroCallId) -> bool {
        let called = call.lookup(db);
        let unread = called.def.is_include() && called.include_file_id(db, call).is_none();
        let foreign = made_up(db, called.def) && !is_language(db, called.def.krate);
        let makes_items = foreign && !self.module.is_block_module(db);
        match called.kind {
            MacroCallKind::FnLike { .. } => unread || makes_items || mentions(db, call, self.name),
            MacroCallKind::Derive { .. } | MacroCallKind::Attr { .. } => made_up(db, called.def),
        }
    }
}

pub(super) fn mentioned(db: &RootDatabase, module: ModuleId, name: &Name) -> bool {
    let mut calls = module.def_map(db)[module].scope.all_macro_calls();
    calls.any(|call| mentions(db, call, name))
}

fn mentions(db: &RootDatabase, call: MacroCallId, name: &Name) -> bool {
    let called = call.lookup(db);
    let MacroCallKind::FnLike { ast_id, .. } = &called.kind else {
        return false;
    };
    let tokens = made_up(db, called.def).then(|| ast_id.to_node(db).token_tree());
    let Some(tokens) = tokens.flatten() else {
        return false;
    };
    let words = MacroWords::of(tokens.syntax());
    let name = shown(name.clone());
    let foreign = !is_language(db, called.def.krate);
    let listed = foreign && words.list(&name);
    listed || words.declare(&name)
}
