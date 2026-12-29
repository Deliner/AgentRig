use super::facts::RustFacts;
use crate::structural_lint::source_reading::{
    Code, attributed, decorated, in_test_context, test_marker,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D146
pub(super) fn mark(attribute: Node<'_>, text: Code<'_>, facts: &mut RustFacts) {
    let marked = test_marker(attribute, text).then(|| decorated(attribute));
    let Some(item) = marked.flatten() else {
        return;
    };
    facts.test_items.push(item.byte_range());
    let holds_tests = match item.node_name() {
        node!(rust "mod_item") => item.field(field!(rust "body")).is_some(),
        node!(rust "function_item")
        | node!(rust "function_signature_item")
        | node!(rust "macro_definition") => true,
        _ => false,
    };
    if holds_tests {
        facts.test_code.push(item.byte_range());
    }
}

pub(super) fn within(item: Node<'_>, text: Code<'_>) -> bool {
    attributed(item, text, test_marker) || in_test_context(item, text)
}
