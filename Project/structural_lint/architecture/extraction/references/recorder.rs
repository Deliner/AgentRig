use super::reference::{Reference, References, Target};
use crate::structural_lint::{architecture::contract_rules::Issue, source_reading};
use grammar_names::{Syntax, field, node};
use std::{collections::BTreeSet, path::Path};
use tree_sitter::Node;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct ScopedName {
    pub name: String,
    pub scope: usize,
}

#[derive(Default)]
pub struct WrittenNames {
    pub called: BTreeSet<ScopedName>,
    pub otherwise: BTreeSet<ScopedName>,
}

pub struct Source<'a> {
    pub path: &'a Path,
    pub text: source_reading::Code<'a>,
    pub written: WrittenNames,
    pub output: References,
}

impl Source<'_> {
    pub fn loader_reference(&mut self, node: Node<'_>) {
        let indirect = !node
            .parent()
            .is_some_and(|parent| parent.field(field!(rust python "function")) == Some(node));
        if indirect {
            self.unsupported(
                node,
                "module loader used as a value needs alias/data-flow analysis",
            );
        }
    }

    pub fn text(&self, node: Node<'_>) -> &str {
        source_reading::text(node, self.text)
    }

    pub fn record(&mut self, node: Node<'_>, target: Target) {
        self.add(Reference {
            line: node.start_position().row + 1,
            target,
            test: false,
        });
    }

    pub fn add(&mut self, reference: Reference) {
        let new = reference.target.repeatable() || !self.output.items.contains(&reference);
        if new {
            self.output.items.push(reference);
        }
    }

    pub fn unsupported(&mut self, node: Node<'_>, reason: &str) {
        self.output.issues.push(Issue {
            path: self.path.into(),
            line: Some(node.start_position().row + 1),
            message: format!("dependency analysis incomplete: {reason}"),
        });
    }

    pub fn literal(&mut self, node: Node<'_>) -> Option<String> {
        let text = self.text(node);
        let interpolation = node
            .named_children(&mut node.walk())
            .any(|child| matches!(child.node_name(), node!(python "interpolation")));
        let static_literal =
            node.node_name() == node!(python "string") && !interpolation && !text.contains('\\');
        if static_literal {
            Some(
                node.named_children(&mut node.walk())
                    .filter(|child| child.node_name() == node!(python "string_content"))
                    .map(|child| self.text(child))
                    .collect(),
            )
        } else {
            self.unsupported(node, "module path needs a static unescaped string literal");
            None
        }
    }
}
