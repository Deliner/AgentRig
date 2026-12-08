use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, in_test_context, text};
use grammar_names::{NodeName, Syntax, field, node};
use tree_sitter::Node;

// DECISION: D089
// DECISION: D168
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(field) = node
        .field(field!(rust "function"))
        .and_then(|function| function.field(field!(rust "field")))
    else {
        return;
    };
    let method = field.node_name() == node!(rust "field_identifier");
    let name = text(field, source);
    let eager = method && matches!(name, "unwrap_or" | "ok_or" | "map_or" | "or");
    let unrelated = !eager;
    if unrelated {
        return;
    }
    let safe = !evaluated(node);
    if safe {
        return;
    }
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(Reference::EagerFallback),
        line: node.start_position().row + 1,
        symbol: name.into(),
        actual: 1,
    });
}
const LITERALS: [NodeName; 6] = [
    node!(rust "string_literal"),
    node!(rust "raw_string_literal"),
    node!(rust "char_literal"),
    node!(rust "boolean_literal"),
    node!(rust "integer_literal"),
    node!(rust "float_literal"),
];
fn evaluated(call: Node<'_>) -> bool {
    let Some(arguments) = call.field(field!(rust "arguments")) else {
        return false;
    };
    let mut cursor = arguments.walk();
    let Some(first) = arguments
        .named_children(&mut cursor)
        .find(|argument| !argument.is_extra())
    else {
        return false;
    };
    propagates(first) || divides(first)
}
fn propagates(node: Node<'_>) -> bool {
    let shortcut = node.node_name() == node!(rust "try_expression");
    if shortcut {
        return true;
    }
    let deferred = node.node_name() == node!(rust "closure_expression");
    if deferred {
        return false;
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor).any(propagates)
}
fn divides(node: Node<'_>) -> bool {
    let binary = node.node_name() == node!(rust "binary_expression");
    let operator = node
        .field(field!(rust "operator"))
        .map(|operator| operator.node_name());
    let divisor = node
        .field(field!(rust "right"))
        .map(|divisor| divisor.node_name());
    let literal = divisor.is_some_and(|kind| LITERALS.contains(&kind));
    let unchecked = binary && operator == Some(node!(rust "/")) && !literal;
    if unchecked {
        return true;
    }
    let deferred = node.node_name() == node!(rust "closure_expression");
    if deferred {
        return false;
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor).any(divides)
}
