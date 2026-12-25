use super::function_scope::leaves;
use crate::structural_lint::source_reading::{Code, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub struct Route<'tree> {
    pub start: Node<'tree>,
    pub end: Node<'tree>,
}

impl<'tree> Route<'tree> {
    pub fn passes(&self, source: Code<'_>) -> bool {
        let mut inner = self.start;
        while let Some(outer) = inner.parent() {
            let shared = self.ends_in(outer);
            if shared {
                return !self.parts_at(inner);
            }
            let left = self.abandoned_by(outer, source);
            if left {
                return false;
            }
            inner = outer;
        }
        true
    }

    fn ends_in(&self, scope: Node<'tree>) -> bool {
        scope.byte_range().contains(&self.end.start_byte())
    }

    fn parts_at(&self, branch: Node<'tree>) -> bool {
        branch
            .parent()
            .is_some_and(|choice| match choice.node_name() {
                node!(rust "match_block") => true,
                node!(rust "if_expression") => {
                    let otherwise = choice
                        .field(field!(rust "alternative"))
                        .is_some_and(|other| self.ends_in(other));
                    otherwise && choice.field(field!(rust "consequence")) == Some(branch)
                }
                _ => false,
            })
    }

    fn abandoned_by(&self, scope: Node<'tree>, source: Code<'_>) -> bool {
        match scope.node_name() {
            node!(rust "return_expression") => self.returned_by(scope),
            node!(rust "block") => self.exits(scope, source),
            _ => false,
        }
    }

    fn exits(&self, node: Node<'tree>, source: Code<'_>) -> bool {
        let part = |part: Option<Node<'tree>>| part.is_some_and(|part| self.exits(part, source));
        match node.node_name() {
            node!(rust "block")
            | node!(rust "expression_statement")
            | node!(rust "else_clause") => part(values(node).into_iter().next_back()),
            node!(rust "if_expression") => {
                part(node.field(field!(rust "consequence")))
                    && part(node.field(field!(rust "alternative")))
            }
            node!(rust "match_expression") => node
                .field(field!(rust "body"))
                .map(values)
                .is_some_and(|arms| arms.iter().all(|arm| part(arm.field(field!(rust "value"))))),
            node!(rust "return_expression") => self.returned_by(node),
            _ => leaves(node, source) || self.turned_by(node, source),
        }
    }

    fn returned_by(&self, exit: Node<'tree>) -> bool {
        std::iter::successors(exit.parent(), |ancestor| ancestor.parent())
            .find(|outer| {
                matches!(
                    outer.node_name(),
                    node!(rust "closure_expression") | node!(rust "async_block")
                )
            })
            .is_none_or(|inner| self.ends_in(inner))
    }

    fn turned_by(&self, exit: Node<'tree>, source: Code<'_>) -> bool {
        let jumps = matches!(
            exit.node_name(),
            node!(rust "continue_expression") | node!(rust "break_expression")
        );
        let target = label(exit, source);
        let named = |outer: Node<'tree>| label(outer, source) == target;
        let turned =
            std::iter::successors(exit.parent(), |ancestor| ancestor.parent()).find(|outer| {
                match outer.node_name() {
                    node!(rust "loop_expression")
                    | node!(rust "while_expression")
                    | node!(rust "for_expression") => target.is_none() || named(*outer),
                    node!(rust "block") => target.is_some() && named(*outer),
                    _ => false,
                }
            });
        jumps && turned.is_some_and(|turned| self.ends_in(turned))
    }
}

fn label<'a>(node: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    values(node)
        .first()
        .filter(|first| first.node_name() == node!(rust "label"))
        .map(|label| text(*label, source))
}
