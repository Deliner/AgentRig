use crate::structural_lint::architecture::rust_semantics::name_resolution::made_up;
use hir::{InFile, Semantics};
use hir_expand::{Lookup, MacroCallId};
use ide_db::RootDatabase;
use syntax::{SyntaxNode, ast};

pub const MOST_EXPANSIONS: usize = 32;

pub enum Opening {
    Source(MacroCallId),
    Resource,
    Expanded {
        call: MacroCallId,
        tree: InFile<SyntaxNode>,
    },
    Unread,
}

pub fn opening(
    semantics: &Semantics<'_, RootDatabase>,
    call: &ast::MacroCall,
    depth: usize,
) -> Opening {
    let Some(id) = semantics.to_def(call) else {
        return Opening::Unread;
    };
    let called = id.lookup(semantics.db).def;
    let includes = called.is_include();
    let embeds = called.is_include_like();
    let readable = !made_up(semantics.db, called) && depth < MOST_EXPANSIONS;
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
