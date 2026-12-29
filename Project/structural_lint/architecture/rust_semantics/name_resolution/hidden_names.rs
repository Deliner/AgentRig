use super::outside_path::{is_language, is_outside};
use crate::structural_lint::architecture::rust_semantics::{
    crate_database::only_named, syntax_reading::MacroWords,
};
use hir_def::ModuleId;
use hir_expand::{
    InFile, Lookup, MacroCallId, MacroCallKind, MacroDefId, MacroDefKind, name::Name,
};
use ide_db::RootDatabase;
use std::collections::HashSet;
use syntax::{AstNode, SyntaxNode, ast};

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

enum Makes {
    Written,
    Anything,
}

pub(super) struct MadeNames {
    makes: Makes,
    written: HashSet<String>,
}

impl MadeNames {
    pub fn of(db: &RootDatabase, module: ModuleId) -> Self {
        let calls = module.def_map(db)[module].scope.all_macro_calls();
        let calls = Vec::from_iter(calls);
        let written = calls.iter().flat_map(|call| written_names(db, *call));
        let mut all = calls.iter();
        let makes = match all.any(|call| makes_anything(db, module, *call)) {
            true => Makes::Anything,
            false => Makes::Written,
        };
        Self {
            makes,
            written: HashSet::from_iter(written),
        }
    }

    pub fn mention(&self, name: &Name) -> bool {
        self.written.contains(name.as_str())
    }

    pub fn may_hold(&self, name: &Name) -> bool {
        match self.makes {
            Makes::Written => self.mention(name),
            Makes::Anything => true,
        }
    }
}

fn makes_anything(db: &RootDatabase, module: ModuleId, call: MacroCallId) -> bool {
    let called = call.lookup(db);
    let made_up = made_up(db, called.def);
    match called.kind {
        MacroCallKind::FnLike { .. } => {
            let unread = called.def.is_include() && called.include_file_id(db, call).is_none();
            let foreign = made_up && !is_language(db, called.def.krate);
            let makes_items = foreign && !module.is_block_module(db);
            unread || makes_items
        }
        MacroCallKind::Derive { .. } | MacroCallKind::Attr { .. } => made_up,
    }
}

pub(super) fn unread_text(db: &RootDatabase, call: MacroCallId) -> Option<InFile<SyntaxNode>> {
    let called = call.lookup(db);
    let MacroCallKind::FnLike { ast_id, .. } = &called.kind else {
        return None;
    };
    let unread = made_up(db, called.def);
    let tokens = unread.then(|| ast_id.to_node(db).token_tree()).flatten()?;
    Some(InFile::new(ast_id.file_id, tokens.syntax().clone()))
}

fn written_names(db: &RootDatabase, call: MacroCallId) -> Vec<String> {
    let Some(text) = unread_text(db, call) else {
        return Vec::new();
    };
    let words = MacroWords::of(&text.value);
    let foreign = !is_language(db, call.lookup(db).def.krate);
    let listed = foreign.then(|| words.listed());
    let names = words
        .declared()
        .into_iter()
        .chain(listed.into_iter().flatten());
    names.map(str::to_owned).collect()
}
