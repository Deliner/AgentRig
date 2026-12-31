use super::outside_path::{is_language, is_outside};
use crate::structural_lint::architecture::rust_semantics::{
    crate_database::only_named,
    syntax_reading::{MacroWords, items_in, open_items},
};
use hir_def::{ModuleId, per_ns::Namespace};
use hir_expand::{
    InFile, Lookup, MacroCallId, MacroCallKind, MacroDefId, MacroDefKind, name::Name,
};
use ide_db::RootDatabase;
use std::collections::HashSet;
use syntax::{
    AstNode, Direction, SyntaxKind, SyntaxNode,
    ast::{self, HasName},
};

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
    closing: HashSet<String>,
    items: HashSet<String>,
    declared: HashSet<String>,
    listed: HashSet<String>,
    values: HashSet<String>,
    macros: HashSet<String>,
}

impl MadeNames {
    pub fn of(db: &RootDatabase, module: ModuleId) -> Self {
        let calls = module.def_map(db)[module].scope.all_macro_calls();
        let calls = Vec::from_iter(calls);
        let mut all = calls.iter();
        let makes = match all.any(|call| makes_anything(db, module, *call)) {
            true => Makes::Anything,
            false => Makes::Written,
        };
        let mut made = Self {
            makes,
            closing: HashSet::new(),
            items: HashSet::new(),
            declared: HashSet::new(),
            listed: HashSet::new(),
            values: HashSet::new(),
            macros: HashSet::new(),
        };
        for call in calls {
            if let Some(text) = unread_text(db, call) {
                let words = MacroWords::of(&text.value);
                let foreign = !is_language(db, call.lookup(db).def.krate);
                let listed = foreign.then(|| words.listed()).into_iter().flatten();
                let taking = match module.is_block_module(db) {
                    true => &mut made.values,
                    false => &mut made.listed,
                };
                let variables = variables_before(db, &text);
                let listed = listed.filter(|word| !variables.contains(*word));
                taking.extend(listed.map(str::to_owned));
                made.closing.extend(items_in(&text.value));
                made.items.extend(open_items(&text.value));
                let declared = words.declared().into_iter();
                made.declared.extend(declared.map(str::to_owned));
                made.macros.extend(words.macros().map(str::to_owned));
            }
        }
        made
    }

    pub fn give_a_macro(&self, name: &Name) -> bool {
        self.macros.contains(name.as_str())
    }

    pub fn macros(&self) -> impl Iterator<Item = &String> {
        self.macros.iter()
    }

    pub fn hide(&self, name: &Name, rest: &[Name], space: Namespace) -> bool {
        match rest {
            [] => self.mention(name, space),
            [_, ..] => self.items.contains(name.as_str()),
        }
    }

    pub fn close(&self, name: &Name, space: Namespace) -> bool {
        match space {
            Namespace::Types => self.closing.contains(name.as_str()),
            Namespace::Values | Namespace::Macros => false,
        }
    }

    fn mention(&self, name: &Name, space: Namespace) -> bool {
        let name = name.as_str();
        let declared = match space {
            Namespace::Types => self.items.contains(name),
            Namespace::Values => self.values.contains(name) || self.declared.contains(name),
            Namespace::Macros => self.declared.contains(name),
        };
        declared || self.listed.contains(name)
    }

    pub fn may_hold(&self, name: &Name, space: Namespace) -> bool {
        match self.makes {
            Makes::Written => self.mention(name, space),
            Makes::Anything => true,
        }
    }
}

fn variables_before(db: &RootDatabase, text: &InFile<SyntaxNode>) -> HashSet<String> {
    let around = text.clone().ancestors_with_macros(db);
    let around = around.take_while(|around| match ast::Item::cast(around.value.clone()) {
        Some(item) => item.syntax().kind() == SyntaxKind::MACRO_CALL,
        None => true,
    });
    let earlier = around.flat_map(|around| around.value.siblings(Direction::Prev).skip(1));
    let declared = earlier.filter_map(ast::LetStmt::cast);
    let patterns = declared.filter_map(|declared| declared.pat());
    let names = patterns.flat_map(|pattern| pattern.syntax().descendants());
    let names = names.filter_map(ast::IdentPat::cast);
    let names = names.filter_map(|variable| variable.name());
    names.map(|name| name.text().to_string()).collect()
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
        MacroCallKind::Derive { .. } | MacroCallKind::Attr { .. } => false,
    }
}

pub(super) fn unread_text(db: &RootDatabase, call: MacroCallId) -> Option<InFile<SyntaxNode>> {
    let called = call.lookup(db);
    let MacroCallKind::FnLike { ast_id, .. } = &called.kind else {
        return None;
    };
    let unread = made_up(db, called.def);
    let written = unread.then(|| ast_id.to_node(db))?;
    let tokens = written.token_tree()?;
    let text = tokens.syntax().clone();
    let in_braces = tokens.l_curly_token().is_some();
    let is_a_value = !in_braces && ends_a_block(&written);
    (!is_a_value).then(|| InFile::new(ast_id.file_id, text))
}

fn ends_a_block(call: &ast::MacroCall) -> bool {
    let value = call.syntax().parent();
    let value = value.filter(|around| ast::MacroExpr::can_cast(around.kind()));
    let around = value.and_then(|value| value.parent());
    around.is_some_and(|around| ast::StmtList::can_cast(around.kind()))
}
