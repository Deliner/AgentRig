use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{ControlFlow, Kind};
use grammar_names::{NodeName, Syntax, field, node};
use std::collections::BTreeSet;
use tree_sitter::Node;

fn named_value(node: Node<'_>) -> bool {
    match node.node_name() {
        node!(rust python "identifier") | node!(rust "self") => true,
        node!(rust python "parenthesized_expression") => {
            let mut cursor = node.walk();
            node.named_children(&mut cursor)
                .find(|child| !child.is_extra())
                .is_some_and(named_value)
        }
        node!(rust python "attribute") => {
            node.field(field!(python "object")).is_some_and(named_value)
        }
        node!(rust "field_expression") => {
            let named_field = node
                .field(field!(rust "field"))
                .is_some_and(|field| field.node_name() == node!(rust "field_identifier"));
            named_field
                && node
                    .field(field!(rust python "value"))
                    .is_some_and(named_value)
        }
        node!(rust "scoped_identifier") => node.field(field!(rust "path")).is_some_and(named_value),
        node!(rust "crate") | node!(rust "super") => true,
        _ => false,
    }
}
pub fn condition(test: Node<'_>, output: &mut Vec<Measurement>) {
    let invalid = !named_value(test);
    if invalid {
        let conditional = test.parent().unwrap_or(test);
        output.push(Measurement {
            kind: Kind::ControlFlow(ControlFlow::NamedIfCondition),
            line: conditional.start_position().row + 1,
            symbol: "if".into(),
            actual: 1,
        });
    }
}
// DECISION: D120
pub fn boolean_expression(node: Node<'_>, output: &mut Vec<Measurement>) {
    let nested = enclosing(node).is_some_and(connective);
    let measured = connective(node) && !nested;
    if measured {
        output.push(Measurement {
            kind: Kind::ControlFlow(ControlFlow::BooleanExpression),
            line: node.start_position().row + 1,
            symbol: "expression".into(),
            actual: operands(node),
        });
    }
}
// DECISION: D156
pub fn mixed_junction(node: Node<'_>) -> Option<usize> {
    let nested = enclosing(node).is_some_and(connective);
    let measured = connective(node) && !nested;
    let mut found = BTreeSet::new();
    junctions(node, &mut found);
    let mixed = measured && found.len() > 1;
    mixed.then_some(node.start_position().row + 1)
}
fn junctions<'a>(node: Node<'a>, found: &mut BTreeSet<NodeName>) {
    let inner = ungrouped(node);
    let operator = match inner.node_name() {
        node!(rust "let_chain") => Some(node!(rust "&&")),
        _ => inner
            .field(field!(rust python "operator"))
            .map(|operator| operator.node_name())
            .filter(|_| connective(inner)),
    };
    let Some(operator) = operator else {
        return;
    };
    found.insert(operator);
    let mut cursor = inner.walk();
    let children: Vec<_> = inner.named_children(&mut cursor).collect();
    for child in children {
        junctions(child, found);
    }
}
fn connective(node: Node<'_>) -> bool {
    match node.node_name() {
        node!(python "boolean_operator") | node!(rust "let_chain") => true,
        node!(rust "binary_expression") => {
            node.field(field!(rust python "operator"))
                .is_some_and(|operator| {
                    matches!(operator.node_name(), node!(rust "&&") | node!(rust "||"))
                })
        }
        _ => false,
    }
}
fn enclosing(node: Node<'_>) -> Option<Node<'_>> {
    let mut parent = node.parent()?;
    while parent.node_name() == node!(rust python "parenthesized_expression") {
        parent = parent.parent()?;
    }
    Some(parent)
}
fn operands(node: Node<'_>) -> usize {
    let inner = ungrouped(node);
    match inner.node_name() {
        node!(rust "let_condition") => 0,
        _ if connective(inner) => {
            let mut cursor = inner.walk();
            inner
                .named_children(&mut cursor)
                .filter(|child| !child.is_extra())
                .map(operands)
                .sum()
        }
        _ => 1,
    }
}
fn ungrouped(node: Node<'_>) -> Node<'_> {
    let grouped = node.node_name() == node!(rust python "parenthesized_expression");
    let mut cursor = node.walk();
    let inner = node
        .named_children(&mut cursor)
        .find(|child| !child.is_extra());
    match inner {
        Some(inner) if grouped => ungrouped(inner),
        _ => node,
    }
}
