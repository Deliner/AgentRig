use super::ignored_error::names;
use crate::structural_lint::source_reading::{Code, descendants, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) struct BoundName<'tree, 'text> {
    binding: Node<'tree>,
    name: &'text str,
    source: Code<'text>,
}

impl<'tree, 'text> BoundName<'tree, 'text> {
    pub(super) fn of(binding: Node<'tree>, source: Code<'text>) -> Option<Self> {
        let pattern = binding.field(field!(rust "pattern"))?;
        let name = text(pattern, source);
        let named = pattern.node_name() == node!(rust "identifier")
            && !name.starts_with(char::is_uppercase);
        named.then_some(Self {
            binding,
            name,
            source,
        })
    }

    pub(super) fn uses(&self) -> Vec<Node<'tree>> {
        self.binding
            .parent()
            .map(descendants)
            .unwrap_or_default()
            .into_iter()
            .filter(|node| node.start_byte() >= self.binding.end_byte())
            .filter(|node| {
                matches!(
                    node.node_name(),
                    node!(rust "identifier") | node!(rust "string_content")
                )
            })
            .filter(|node| names(*node, self.name, self.source) && !self.rebound(*node))
            .collect()
    }

    fn rebound(&self, node: Node<'tree>) -> bool {
        let scope = self.binding.parent();
        let mut inner = node;
        while let Some(outer) = inner.parent() {
            let hidden = self.hides(outer, inner.start_byte());
            if hidden {
                return true;
            }
            let reached = Some(outer) == scope;
            if reached {
                return false;
            }
            inner = outer;
        }
        true
    }

    fn hides(&self, outer: Node<'tree>, place: usize) -> bool {
        let holds =
            |part: Option<Node<'tree>>| part.is_some_and(|part| part.byte_range().contains(&place));
        let pattern = outer.field(field!(rust "pattern"));
        match outer.node_name() {
            node!(rust "match_arm") => self.binds(pattern.and_then(|whole| whole.child(0))),
            node!(rust "closure_expression") => self.binds(outer.field(field!(rust "parameters"))),
            node!(rust "let_declaration") | node!(rust "let_condition") => holds(pattern),
            node!(rust "for_expression") => {
                self.binds(pattern) && !holds(outer.field(field!(rust "value")))
            }
            node!(rust "if_expression") => {
                holds(outer.field(field!(rust "consequence"))) && self.condition_binds(outer)
            }
            node!(rust "while_expression") => {
                holds(outer.field(field!(rust "body"))) && self.condition_binds(outer)
            }
            node!(rust "block") => values(outer)
                .into_iter()
                .filter(|item| item.start_byte() >= self.binding.end_byte())
                .filter(|item| item.end_byte() <= place)
                .filter(|item| item.node_name() == node!(rust "let_declaration"))
                .any(|item| self.binds(item.field(field!(rust "pattern")))),
            _ => false,
        }
    }

    fn condition_binds(&self, branch: Node<'tree>) -> bool {
        branch
            .field(field!(rust "condition"))
            .map(descendants)
            .unwrap_or_default()
            .into_iter()
            .filter(|part| part.node_name() == node!(rust "let_condition"))
            .any(|condition| self.binds(condition.field(field!(rust "pattern"))))
    }

    fn binds(&self, pattern: Option<Node<'tree>>) -> bool {
        pattern
            .map(descendants)
            .unwrap_or_default()
            .into_iter()
            .any(|part| {
                part.node_name() == node!(rust "identifier") && text(part, self.source) == self.name
            })
    }
}
