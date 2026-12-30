use super::{
    attribute_words::{DERIVES, ItemMacro},
    code_paths::whole_path,
    macro_text::TokenPath,
    serde_keys::{SerdeKey, SerdeName, serde_keys},
    walk::Walk,
};
use crate::structural_lint::architecture::rust_semantics::{
    name_asking::{Reply, WhenMissing, Written},
    name_resolution::written_context,
    syntax_reading::is_standard,
};
use hir::{HirFileId, InFile};
use hir_def::per_ns::Namespace;
use hir_expand::mod_path::ModPath;
use syntax::{AstNode, SyntaxNode, ast};

const APPLIED: [Namespace; 1] = [Namespace::Macros];
const SERDE: &str = "serde";

struct Applied {
    path: ast::Path,
    tokens: Option<ast::TokenTree>,
    value: Option<ast::Expr>,
}

impl Applied {
    fn of(meta: &ast::Meta) -> Option<Self> {
        let (path, tokens, value) = match meta {
            ast::Meta::PathMeta(meta) => (meta.path(), None, None),
            ast::Meta::KeyValueMeta(meta) => (meta.path(), None, meta.expr()),
            ast::Meta::TokenTreeMeta(meta) => (meta.path(), meta.token_tree(), None),
            ast::Meta::CfgAttrMeta(_) | ast::Meta::CfgMeta(_) | ast::Meta::UnsafeMeta(_) => {
                return None;
            }
        };
        path.map(|path| Self {
            path,
            tokens,
            value,
        })
    }

    fn derives(&self) -> bool {
        let name = self.path.syntax().text();
        DERIVES.iter().any(|derive| name == *derive)
    }
}

impl Walk<'_, '_> {
    pub fn attributes(&mut self, owner: InFile<&SyntaxNode>, metas: &[ast::Meta]) {
        let applied = Vec::from_iter(metas.iter().filter_map(Applied::of));
        let (derives, others): (Vec<_>, Vec<_>) = applied
            .into_iter()
            .partition(|applied| applied.derives() || self.leads_to_derive(owner, applied));
        for applied in derives {
            let is_by_a_path = !applied.derives();
            if is_by_a_path {
                self.applied(owner, &applied.path);
            }
            if let Some(tokens) = &applied.tokens {
                self.derived(owner.file_id, tokens.syntax());
            }
        }
        for applied in others {
            self.attribute(owner, &applied);
        }
    }

    fn leads_to_derive(&mut self, owner: InFile<&SyntaxNode>, applied: &Applied) -> bool {
        let is_serde = applied.path.syntax().text() == SERDE;
        let is_plain = is_serde || applied.tokens.is_none() || is_known(&applied.path);
        if is_plain {
            return false;
        }
        let around = around(owner);
        let written = self.written(owner.file_id, &around, &applied.path);
        let foreign = written.and_then(|written| self.asker.foreign(&written));
        foreign.is_some_and(|path| {
            let ends = path.rsplit("::").next();
            path.starts_with("std::") && ends.is_some_and(|name| DERIVES.contains(&name))
        })
    }

    fn written<'n>(
        &self,
        file: HirFileId,
        around: &'n SyntaxNode,
        path: &ast::Path,
    ) -> Option<Written<'n>> {
        let whole = self.whole(file, path)?;
        Some(Written {
            range: path.syntax().text_range(),
            ..named(file, around, whole)
        })
    }

    fn attribute(&mut self, owner: InFile<&SyntaxNode>, applied: &Applied) {
        let file = owner.file_id;
        if let Some(value) = &applied.value {
            self.visit(file, value.syntax());
        }
        let name = applied.path.syntax().text().to_string();
        let tokens = applied.tokens.as_ref().map(ast::TokenTree::syntax);
        match (name.as_str(), tokens) {
            (SERDE, Some(tokens)) => self.serde(file, tokens),
            _ if is_known(&applied.path) => {}
            (_, tokens) => {
                self.applied(owner, &applied.path);
                if let Some(tokens) = tokens {
                    self.text_of_an_attribute(file, tokens);
                }
            }
        }
    }

    fn applied(&mut self, owner: InFile<&SyntaxNode>, path: &ast::Path) {
        let around = around(owner);
        let Some(written) = self.written(owner.file_id, &around, path) else {
            return;
        };
        let name = written.path.as_ident();
        let may_be_a_helper = name.is_some_and(|name| {
            let mut item_macros = self.item_macros.iter();
            item_macros.any(|applied| applied.may_own(name.as_str()))
        });
        let missing = match may_be_a_helper {
            true => WhenMissing::StaySilent,
            false => WhenMissing::Report,
        };
        self.item_macro(&written, missing);
    }

    fn item_macro(&mut self, written: &Written<'_>, missing: WhenMissing) -> ItemMacro {
        let reply = self.asker.ask(written);
        let applied = ItemMacro {
            foreign: self.asker.foreign(written),
        };
        match &reply {
            Reply::Found(_) => self.item_macros.push(applied.clone()),
            Reply::Missing => {}
        }
        self.asker.conclude(written, reply, missing);
        applied
    }

    fn derived(&mut self, file: HirFileId, tokens: &SyntaxNode) {
        for TokenPath { path, range, .. } in self.token_paths(file, tokens) {
            let written = Written {
                range,
                ..named(file, tokens, path)
            };
            let derive = self.item_macro(&written, WhenMissing::Report);
            self.unread_derive(&written, &derive);
        }
    }

    fn unread_derive(&mut self, written: &Written<'_>, derive: &ItemMacro) {
        let place = self.asker.place(written.file, written.range);
        let foreign = derive.foreign.as_ref();
        if let (Some(place), Some(path), false) = (place, foreign, derive.is_read()) {
            let text = format!("Rust derive expansion is not analyzed: {path}");
            self.asker.note(place, text);
        }
    }

    fn serde(&mut self, file: HirFileId, tokens: &SyntaxNode) {
        for key in serde_keys(tokens) {
            match key {
                SerdeKey::Names(SerdeName { path, range, space }) => {
                    let context = written_context(self.db, file, range);
                    let path = whole_path(self.db, &path, &mut |_| context);
                    if let Some(path) = path.filter(|path| !is_of_the_type(path)) {
                        let written = Written {
                            range,
                            spaces: &[space],
                            ..named(file, tokens, path)
                        };
                        self.asker.tell(&written, WhenMissing::Report);
                    }
                }
                SerdeKey::Unknown(range) => {
                    let reason =
                        "Serde attribute requires supported literal metadata or callback path";
                    let place = self.asker.place(file, range);
                    if let Some(place) = place {
                        self.asker.note(place, reason.to_owned());
                    }
                }
            }
        }
    }
}

fn around(owner: InFile<&SyntaxNode>) -> SyntaxNode {
    let around = owner.value.parent();
    let around = around.filter(|_| ast::Item::can_cast(owner.value.kind()));
    around.unwrap_or_else(|| owner.value.clone())
}

fn named(file: HirFileId, node: &SyntaxNode, path: ModPath) -> Written<'_> {
    Written {
        file,
        node,
        range: node.text_range(),
        path,
        spaces: &APPLIED,
        line: None,
    }
}

fn is_of_the_type(path: &ModPath) -> bool {
    let first = path.segments().first();
    first.is_some_and(|name| name.as_str() == "Self")
}

fn is_known(path: &ast::Path) -> bool {
    let names = path.segments().filter_map(|segment| segment.name_ref());
    let names = Vec::from_iter(names.map(|name| name.text().to_string()));
    is_standard(&Vec::from_iter(names.iter().map(String::as_str)))
}
