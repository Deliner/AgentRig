use super::{
    attribute_words::is_standard,
    macro_text::TokenPath,
    serde_keys::{SerdeKey, serde_keys},
    walk::Walk,
};
use crate::structural_lint::architecture::rust_semantics::{
    name_asking::{Reply, WhenMissing, Written},
    name_resolution::is_one_word,
};
use hir::{HirFileId, InFile};
use hir_def::per_ns::Namespace;
use hir_expand::mod_path::ModPath;
use syntax::{AstNode, SyntaxNode, ast};

const APPLIED: [Namespace; 1] = [Namespace::Macros];

const DERIVE: &str = "derive";
const DERIVES: [&str; 2] = ["std::", "serde::"];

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
        self.path.syntax().text() == DERIVE
    }
}

impl Walk<'_, '_> {
    pub fn attributes(&mut self, owner: InFile<&SyntaxNode>, metas: &[ast::Meta]) {
        let applied = metas.iter().filter_map(Applied::of);
        let (derives, others): (Vec<_>, Vec<_>) = applied.partition(Applied::derives);
        for applied in derives.into_iter().chain(others) {
            self.attribute(owner, &applied);
        }
    }

    fn attribute(&mut self, owner: InFile<&SyntaxNode>, applied: &Applied) {
        let file = owner.file_id;
        if let Some(value) = &applied.value {
            self.visit(file, value.syntax());
        }
        let name = applied.path.syntax().text().to_string();
        let tokens = applied.tokens.as_ref().map(ast::TokenTree::syntax);
        match (name.as_str(), tokens) {
            (DERIVE, Some(tokens)) => self.derived(file, tokens),
            ("serde", Some(tokens)) => self.serde(file, tokens),
            _ if is_known(&applied.path) => {}
            (_, tokens) => {
                self.applied(owner, &applied.path);
                if let Some(tokens) = tokens {
                    self.text(file, tokens);
                }
            }
        }
    }

    fn applied(&mut self, owner: InFile<&SyntaxNode>, path: &ast::Path) {
        let file = owner.file_id;
        let Some(whole) = self.whole(file, path) else {
            return;
        };
        let may_be_a_helper = is_one_word(&whole) && self.derives > 0;
        let missing = match may_be_a_helper {
            true => WhenMissing::StaySilent,
            false => WhenMissing::Report,
        };
        let around = owner.value.parent();
        let around = around.filter(|_| ast::Item::can_cast(owner.value.kind()));
        let written = Written {
            range: path.syntax().text_range(),
            ..named(file, around.as_ref().unwrap_or(owner.value), whole)
        };
        self.asker.tell(&written, missing);
    }

    fn derived(&mut self, file: HirFileId, tokens: &SyntaxNode) {
        for TokenPath { path, range, .. } in self.token_paths(file, tokens) {
            let written = Written {
                range,
                ..named(file, tokens, path)
            };
            let reply = self.asker.ask(&written);
            let elsewhere = match &reply {
                Reply::Found(sources) => sources.is_empty(),
                Reply::Missing => false,
            };
            self.derives += usize::from(elsewhere);
            self.unread_derive(&written);
            self.asker.conclude(&written, reply, WhenMissing::Report);
        }
    }

    fn unread_derive(&mut self, written: &Written<'_>) {
        let place = self.asker.place(written.file, written.range);
        let foreign = self.asker.foreign(written);
        let unknown = foreign.filter(|path| !DERIVES.iter().any(|known| path.starts_with(known)));
        if let Some((place, path)) = place.zip(unknown) {
            let text = format!("Rust derive expansion is not analyzed: {path}");
            self.asker.note(place, text);
        }
    }

    fn serde(&mut self, file: HirFileId, tokens: &SyntaxNode) {
        for key in serde_keys(tokens) {
            match key {
                SerdeKey::Names { path, range } => {
                    if let Some(path) = self.read_path(file, &path, range) {
                        let written = Written {
                            range,
                            spaces: &[Namespace::Values],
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

fn is_known(path: &ast::Path) -> bool {
    let names = path.segments().filter_map(|segment| segment.name_ref());
    let names = Vec::from_iter(names.map(|name| name.text().to_string()));
    is_standard(&Vec::from_iter(names.iter().map(String::as_str)))
}
