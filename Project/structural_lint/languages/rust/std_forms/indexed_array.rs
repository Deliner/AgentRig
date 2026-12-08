use super::call_syntax::calls;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D205
pub(super) fn inspect(node: Node<'_>, output: &mut Vec<Measurement>) {
    let flagged =
        node.node_name() == node!(rust "index_expression") && listed(node).is_some_and(calls);
    if flagged {
        output.push(Measurement {
            kind: Kind::Reference(Reference::IndexedArrayLiteral),
            line: node.start_position().row + 1,
            symbol: "[..][index]".into(),
            actual: 1,
        });
    }
}
fn listed(indexed: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = indexed.walk();
    let mut parts = indexed
        .named_children(&mut cursor)
        .filter(|part| !part.is_extra());
    let array = parts.next()?;
    let index = parts.next()?;
    let array_literal = array.node_name() == node!(rust "array_expression");
    let elements = array_literal && array.field(field!(rust "length")).is_none();
    let whole =
        index.node_name() == node!(rust "range_expression") && index.named_child_count() == 0;
    let selected = index.node_name() != node!(rust "integer_literal") && !whole;
    (elements && selected).then_some(array)
}
