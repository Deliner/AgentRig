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
        let last = values(scope).into_iter().next_back();
        match scope.node_name() {
            node!(rust "return_expression") => true,
            node!(rust "block") => last.is_some_and(|last| {
                let statement = last.node_name() == node!(rust "expression_statement");
                let ending = if statement {
                    last.named_child(0)
                } else {
                    Some(last)
                };
                ending
                    .is_some_and(|ending| leaves(ending, source) || self.turned_by(ending, source))
            }),
            _ => false,
        }
    }

    fn turned_by(&self, exit: Node<'tree>, source: Code<'_>) -> bool {
        let jumps = matches!(
            exit.node_name(),
            node!(rust "continue_expression") | node!(rust "break_expression")
        );
        let target = label(exit, source);
        let turned = std::iter::successors(exit.parent(), |ancestor| ancestor.parent())
            .filter(|outer| {
                matches!(
                    outer.node_name(),
                    node!(rust "loop_expression")
                        | node!(rust "while_expression")
                        | node!(rust "for_expression")
                )
            })
            .find(|outer| target.is_none() || label(*outer, source) == target);
        jumps && turned.is_some_and(|turned| self.ends_in(turned))
    }
}

fn label<'a>(node: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    values(node)
        .first()
        .filter(|first| first.node_name() == node!(rust "label"))
        .map(|label| text(*label, source))
}
