use super::attributes::{attribute_path, attributed};
use super::cfg_flags::cfg_marker;
use super::code::Code;
use super::path_names::last_segment;
use grammar_names::{Syntax, node};
use tree_sitter::Node;

// DECISION: D148
pub fn in_test_context(node: Node<'_>, source: Code<'_>) -> bool {
    let mut current = node;
    while let Some(parent) = current.parent() {
        let item = matches!(
            parent.node_name(),
            node!(rust "mod_item")
                | node!(rust "function_item")
                | node!(rust "function_signature_item")
                | node!(rust "macro_definition")
        );
        let test = item && attributed(parent, source, test_marker);
        if test {
            return true;
        }
        current = parent;
    }
    false
}
pub fn test_marker(node: Node<'_>, source: Code<'_>) -> bool {
    let named_test = attribute_path(node).is_some_and(|path| last_segment(path, source) == "test");
    named_test || cfg_marker(node, source, "test")
}
