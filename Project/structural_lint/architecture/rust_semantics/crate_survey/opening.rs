use crate::structural_lint::architecture::rust_semantics::name_resolution::made_up;
use hir::{InFile, Semantics};
use hir_expand::{Lookup, MacroCallId, MacroDefId, MacroDefKind};
use ide_db::RootDatabase;
use syntax::{SyntaxNode, ast};

pub enum Opening {
    Source(MacroCallId),
    Resource,
    Expanded {
        call: MacroCallId,
        tree: InFile<SyntaxNode>,
    },
    Unread,
}

pub fn opening(semantics: &Semantics<'_, RootDatabase>, call: &ast::MacroCall) -> Opening {
    let Some(id) = semantics.to_def(call) else {
        return Opening::Unread;
    };
    let called = id.lookup(semantics.db).def;
    let includes = called.is_include();
    let embeds = called.is_include_like();
    let readable = !runs_a_program(called) && !made_up(semantics.db, called);
    match (includes, embeds, readable) {
        (true, _, _) => Opening::Source(id),
        (false, true, _) => Opening::Resource,
        (false, false, true) => {
            let tree = semantics.expand_macro_call(call);
            tree.map_or(Opening::Unread, |tree| Opening::Expanded { call: id, tree })
        }
        (false, false, false) => Opening::Unread,
    }
}

fn runs_a_program(called: MacroDefId) -> bool {
    match called.kind {
        MacroDefKind::ProcMacro(..) => true,
        MacroDefKind::Declarative(..)
        | MacroDefKind::BuiltIn(..)
        | MacroDefKind::BuiltInAttr(..)
        | MacroDefKind::BuiltInDerive(..)
        | MacroDefKind::BuiltInEager(..)
        | MacroDefKind::UnimplementedBuiltIn(_) => false,
    }
}
