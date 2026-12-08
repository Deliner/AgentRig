use super::call_syntax::{calls, method, sole_argument};
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::Code;
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D208
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let computed =
        method(node, source).is_some_and(|(name, receiver)| name == "filter" && calls(receiver));
    let flagged = computed && sole_argument(node).is_some_and(ignores_the_value);
    if flagged {
        output.push(Measurement {
            kind: Kind::Reference(Reference::OuterFlagFilter),
            line: node.start_position().row + 1,
            symbol: "filter".into(),
            actual: 1,
        });
    }
}
fn ignores_the_value(argument: Node<'_>) -> bool {
    let closure = argument.node_name() == node!(rust "closure_expression");
    let wildcard = argument
        .field(field!(rust "parameters"))
        .is_some_and(|list| {
            list.child_count() == 3
                && list
                    .child(1)
                    .is_some_and(|only| only.node_name() == node!(rust "_"))
        });
    let free = argument
        .field(field!(rust "body"))
        .is_some_and(|body| !calls(body));
    closure && wildcard && free
}
