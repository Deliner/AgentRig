use crate::structural_lint::source_reading::{Code, sole, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn method<'t, 's>(call: Node<'t>, source: Code<'s>) -> Option<(&'s str, Node<'t>)> {
    let invoked = call.node_name() == node!(rust "call_expression");
    let function = invoked
        .then(|| call.field(field!(rust "function")))
        .flatten()?;
    let field = function.field(field!(rust "field"))?;
    Some((text(field, source), function.field(field!(rust "value"))?))
}
pub(super) fn sole_argument(call: Node<'_>) -> Option<Node<'_>> {
    sole(call.field(field!(rust "arguments"))?)
}
pub(super) fn calls(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    let found = node.node_name() == node!(rust "call_expression");
    found || node.named_children(&mut cursor).any(calls)
}
