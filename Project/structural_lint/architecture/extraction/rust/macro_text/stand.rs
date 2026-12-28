use super::pieces::{Pieces, literal};
use crate::structural_lint::architecture::extraction::references::{Made, Position, Source};
use crate::structural_lint::architecture::extraction::rust::syntax::{compact, opens_generics};
use grammar_names::{NodeName, Syntax, node};
use tree_sitter::Node;

#[derive(Clone, Copy)]
pub enum Way {
    Called,
    Otherwise,
}

// DECISION: D105
pub(super) struct Stand<'a, 't> {
    pub(super) source: &'a Source<'a>,
    pub(super) pieces: &'a Pieces<'t>,
    pub(super) index: usize,
}

impl<'t> Stand<'_, 't> {
    pub(super) fn token(&self) -> Option<Node<'t>> {
        self.pieces.token(self.index)
    }

    pub(super) fn back(&self, steps: usize) -> Option<Node<'t>> {
        self.pieces.token(self.index.checked_sub(steps)?)
    }

    pub(super) fn before(&self) -> Option<Node<'t>> {
        self.back(1)
    }

    pub(super) fn after(&self) -> Option<Node<'t>> {
        self.pieces.token(self.index + 1)
    }

    pub(super) fn position(&self) -> Position {
        self.pieces.position(self.source, self.index)
    }

    pub(super) fn text(&self, token: Option<Node<'_>>) -> String {
        token.map_or_else(String::new, |token| compact(self.source.text(token)))
    }

    pub(super) fn word(&self) -> Option<Node<'t>> {
        self.token().filter(|token| match token.node_name() {
            node!(rust "identifier") => true,
            node!(rust "metavariable") => self.source.text(*token) != "$crate",
            _ => false,
        })
    }

    pub(super) fn way(&self) -> Option<Way> {
        let after = self.after();
        let beyond = self.pieces.token(self.index + 2);
        let generic = beyond.is_some_and(opens_generics);
        let before = self.before().map(|before| before.node_name());
        match (before, after.map(|after| after.node_name())) {
            _ if self.as_a_named_argument() => None,
            (Some(node!(rust ".") | node!(rust "::")), _) => None,
            (Some(node!(rust "fn") | node!(rust "struct")), _) => Some(Way::Otherwise),
            (_, Some(node!(rust "::"))) if generic => Some(Way::Called),
            (_, Some(node!(rust "::"))) => None,
            _ if after.is_some_and(parenthesized) => Some(Way::Called),
            _ => Some(Way::Otherwise),
        }
    }

    pub(super) fn as_an_item(&self) -> Option<Made> {
        let before = self.before();
        let opened = before.is_some_and(|before| {
            let reference = self.source.text(before) == "ref";
            reference || before.node_name() == node!(rust "mutable_specifier")
        });
        let constant = self.back(2).filter(|before| {
            let constant = before.node_name() == node!(rust "static");
            constant && opened
        });
        let braces = self.after().is_some_and(braced);
        Some(match constant.or(before)?.node_name() {
            node!(rust "fn") | node!(rust "const") | node!(rust "static") => Made::Value,
            node!(rust "struct") if braces => Made::Type,
            node!(rust "struct") => Made::Either,
            node!(rust "enum") | node!(rust "union") | node!(rust "trait") | node!(rust "type") => {
                Made::Type
            }
            _ => return None,
        })
    }

    pub(super) fn as_a_variant(&self) -> bool {
        self.before().is_none_or(|before| {
            matches!(
                before.node_name(),
                node!(rust "{") | node!(rust ",") | node!(rust "token_tree")
            )
        })
    }

    pub(super) fn as_a_binding(&self) -> bool {
        let name = self.text(self.token());
        let entered = self.after().is_some_and(|after| {
            let path = matches!(after.node_name(), node!(rust "::") | node!(rust "!"));
            path || parenthesized(after)
        });
        let within = self
            .before()
            .is_some_and(|before| before.node_name() == node!(rust "::"));
        let constant = name.starts_with(char::is_uppercase);
        let excluded = entered || within || constant;
        !excluded
    }

    pub(super) fn as_a_closure_parameter(&self) -> bool {
        let before = self.before().map(|before| before.node_name());
        let after = self.after().map(|after| after.node_name());
        let ended = matches!(
            after,
            Some(node!(rust "|") | node!(rust ",") | node!(rust ":"))
        );
        ended && before == Some(node!(rust "|"))
    }

    fn as_a_named_argument(&self) -> bool {
        let before = self.before().map(|before| before.node_name());
        let after = self.after().map(|after| after.node_name());
        let listed = matches!(before, Some(node!(rust "(") | node!(rust ",")));
        listed && after == Some(node!(rust "="))
    }

    pub(super) fn as_an_argument(&self) -> bool {
        let entered = self.after().is_some_and(|after| {
            let path = matches!(
                after.node_name(),
                node!(rust "::") | node!(rust ".") | node!(rust "!")
            );
            path || parenthesized(after)
        });
        let first = self.before().is_none_or(|before| {
            matches!(
                before.node_name(),
                node!(rust "(")
                    | node!(rust "[")
                    | node!(rust "{")
                    | node!(rust ",")
                    | node!(rust ";")
                    | node!(rust "let")
                    | node!(rust "mutable_specifier")
                    | node!(rust "identifier")
            )
        });
        first && !entered && !self.as_a_named_argument()
    }

    pub(super) fn as_an_entry(&self) -> bool {
        let first = self.before().is_none_or(|before| {
            matches!(
                before.node_name(),
                node!(rust "(")
                    | node!(rust "[")
                    | node!(rust "{")
                    | node!(rust ",")
                    | node!(rust ";")
                    | node!(rust "pub")
                    | node!(rust "token_tree")
            )
        });
        let filled = self.after().is_some_and(|after| {
            let within = Vec::from_iter(after.named_children(&mut after.walk()));
            !within.is_empty() && !within.into_iter().any(literal)
        });
        let beyond = self.pieces.token(self.index + 2);
        let asked = beyond
            .is_some_and(|sign| matches!(sign.node_name(), node!(rust ".") | node!(rust "?")));
        first && filled && !asked
    }

    pub(super) fn as_an_attribute(&self) -> bool {
        let bracketed = self
            .token()
            .is_some_and(|group| opening(group) == Some(node!(rust "[")));
        let before = self.before().map(|before| before.node_name());
        let sign = match before {
            Some(node!(rust "!")) => self.back(2).map(|before| before.node_name()),
            _ => before,
        };
        bracketed && sign == Some(node!(rust "#"))
    }

    pub(super) fn as_the_text_of(&self) -> Option<String> {
        let sign = self.before()?;
        let called = sign.node_name() == node!(rust "!");
        let mut names = vec![self.segment(2).filter(|_| called)?];
        let mut steps = 3;
        while self.colons(steps) {
            let owner = self.segment(steps + 1);
            let first = owner.is_none();
            names.push(owner.unwrap_or_default());
            if first {
                break;
            }
            steps += 2;
        }
        names.reverse();
        Some(names.join("::"))
    }

    fn colons(&self, steps: usize) -> bool {
        let sign = self.back(steps).map(|sign| sign.node_name());
        sign == Some(node!(rust "::"))
    }

    fn segment(&self, steps: usize) -> Option<String> {
        let name = self.back(steps)?;
        match name.node_name() {
            node!(rust "identifier")
            | node!(rust "crate")
            | node!(rust "self")
            | node!(rust "super") => Some(self.text(Some(name))),
            node!(rust "metavariable") => {
                let name = self.text(Some(name));
                Some(name.replace("$crate", "crate"))
            }
            _ => None,
        }
    }
}

fn opening(group: Node<'_>) -> Option<NodeName> {
    group.child(0).map(|bracket| bracket.node_name())
}

fn parenthesized(token: Node<'_>) -> bool {
    opening(token) == Some(node!(rust "("))
}

pub(super) fn braced(token: Node<'_>) -> bool {
    opening(token) == Some(node!(rust "{"))
}
