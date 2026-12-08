use super::call_syntax::{method, sole_argument};
use crate::structural_lint::source_reading::{Code, last_segment};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D209
pub(super) fn inspect(arithmetic: Node<'_>, source: Code<'_>) -> Option<&'static str> {
    let operator = arithmetic.field(field!(rust "operator"))?.node_name();
    let growing = matches!(operator, node!(rust "+") | node!(rust "*"));
    let operands = [
        arithmetic.field(field!(rust "left"))?,
        arithmetic.field(field!(rust "right"))?,
    ];
    let bounded = growing && operands.into_iter().any(|operand| maximum(operand, source));
    bounded.then_some("MAX")
}
fn maximum(operand: Node<'_>, source: Code<'_>) -> bool {
    let fallback = method(operand, source).is_some_and(|(name, _)| name == "unwrap_or");
    fallback
        && sole_argument(operand).is_some_and(|argument| last_segment(argument, source) == "MAX")
}
