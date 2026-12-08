use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Signature};
use crate::structural_lint::source_reading::{Code, descendants, in_test_context, text, type_name};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const MIRRORS: &[&str] = &["PartialEq", "Hash", "PartialOrd", "Ord", "Clone"];

// DECISION: D156
pub(super) fn inspect(implementation: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let contract = implementation
        .field(field!(rust "trait"))
        .and_then(|path| type_name(path, source))
        .filter(|name| MIRRORS.contains(name));
    let owner = implementation
        .field(field!(rust "type"))
        .and_then(|path| type_name(path, source));
    let (Some(contract), Some(owner), Some(body)) =
        (contract, owner, implementation.field(field!(rust "body")))
    else {
        return;
    };
    let nodes = descendants(body);
    let accessed = nodes.iter().any(|node| self_field(*node));
    let complete = nodes.iter().any(|node| exhaustive(*node, owner, source));
    let covered = !accessed || complete;
    let allowed = covered || in_test_context(implementation, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Signature(Signature::PartialImpl),
        line: implementation.start_position().row + 1,
        symbol: format!("{contract} for {owner}"),
        actual: 1,
    });
}
fn self_field(node: Node<'_>) -> bool {
    node.node_name() == node!(rust "field_expression")
        && node
            .field(field!(rust "value"))
            .is_some_and(|value| value.node_name() == node!(rust "self"))
}
fn exhaustive(node: Node<'_>, owner: &str, source: Code<'_>) -> bool {
    let (path, list) = match node.node_name() {
        node!(rust "struct_pattern") | node!(rust "tuple_struct_pattern") => {
            (node.field(field!(rust "type")), Some(node))
        }
        node!(rust "struct_expression") => (
            node.field(field!(rust "name")),
            node.field(field!(rust "body")),
        ),
        _ => (None, None),
    };
    let (Some(path), Some(list)) = (path, list) else {
        return false;
    };
    let name = text(path, source);
    let mut cursor = list.walk();
    let open = list.named_children(&mut cursor).any(|child| {
        let kind = child.node_name();
        kind == node!(rust "remaining_field_pattern")
            || kind == node!(rust "base_field_initializer")
    });
    let named = name == "Self" || name == owner;
    named && !open
}
