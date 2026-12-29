use super::{calls, facts::RustFacts, test_code, visibility};
use crate::structural_lint::source_reading::Code;
use grammar_names::{Syntax, node};
use tree_sitter::Node;

pub fn facts(root: Node<'_>, text: Code<'_>) -> RustFacts {
    let mut facts = RustFacts::default();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        match node.node_name() {
            node!(rust "attribute_item") => {
                test_code::mark(node, text, &mut facts);
                continue;
            }
            node!(rust "inner_attribute_item") => continue,
            node!(rust "call_expression") => {
                facts.propagated_calls.extend(calls::called(node, text));
            }
            node!(rust "token_tree") | node!(rust "token_repetition") => {
                facts.propagated_calls.extend(calls::in_tokens(node, text));
            }
            node!(rust "visibility_modifier") => {
                facts
                    .path_visibilities
                    .extend(visibility::by_path(node, text));
            }
            _ => {}
        }
        facts.names_others |= names_others(node);
        let mut cursor = node.walk();
        let children = Vec::from_iter(node.named_children(&mut cursor));
        pending.extend(children.into_iter().rev());
    }
    facts
}

fn names_others(node: Node<'_>) -> bool {
    matches!(
        node.node_name(),
        node!(rust "use_declaration")
            | node!(rust "scoped_identifier")
            | node!(rust "scoped_type_identifier")
            | node!(rust "macro_invocation")
    )
}
