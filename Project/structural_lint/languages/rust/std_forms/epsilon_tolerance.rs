use crate::structural_lint::source_reading::{Code, last_segment, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D181
pub(super) fn inspect(comparison: Node<'_>, source: Code<'_>) -> Option<&'static str> {
    let operator = comparison.field(field!(rust "operator"))?.node_name();
    let compared = matches!(
        operator,
        node!(rust "<") | node!(rust "<=") | node!(rust ">") | node!(rust ">=") | node!(rust "==")
    );
    let operands = [
        comparison.field(field!(rust "left"))?,
        comparison.field(field!(rust "right"))?,
    ];
    let tolerance = compared && operands.into_iter().any(|operand| epsilon(operand, source));
    tolerance.then_some("EPSILON")
}
fn epsilon(operand: Node<'_>, source: Code<'_>) -> bool {
    let mut current = bare(operand);
    while let Some(inner) = current.named_child(0).filter(|_| negated(current)) {
        current = bare(inner);
    }
    let scoped = current.node_name() == node!(rust "scoped_identifier");
    let named = current
        .field(field!(rust "name"))
        .is_some_and(|name| text(name, source) == "EPSILON");
    let floating = current
        .field(field!(rust "path"))
        .is_some_and(|path| matches!(last_segment(path, source), "f32" | "f64"));
    scoped && named && floating
}
fn negated(operand: Node<'_>) -> bool {
    operand.node_name() == node!(rust "unary_expression")
        && operand
            .child(0)
            .is_some_and(|sign| sign.node_name() == node!(rust "-"))
}
fn bare(mut operand: Node<'_>) -> Node<'_> {
    while let Some(inner) = operand
        .named_child(0)
        .filter(|_| operand.node_name() == node!(rust "parenthesized_expression"))
    {
        operand = inner;
    }
    operand
}
