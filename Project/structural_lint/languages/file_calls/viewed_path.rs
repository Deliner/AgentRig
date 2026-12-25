use crate::structural_lint::source_reading::{Code, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const SAME: [&str; 2] = ["as_path", "clone"];

pub fn viewed_path<'a>(node: Node<'a>, source: Code<'_>) -> Node<'a> {
    let mut current = node;
    while let Some(inner) = wrapped(current, source) {
        current = inner;
    }
    current
}

fn wrapped<'a>(node: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    match node.node_name() {
        node!(rust "reference_expression") => node.field(field!(rust "value")),
        node!(rust "call_expression") => {
            let access = node
                .field(field!(rust "function"))
                .filter(|function| function.node_name() == node!(rust "field_expression"))?;
            let empty = node.field(field!(rust "arguments"))?.named_child_count() == 0;
            let viewed = empty && SAME.contains(&text(access.field(field!(rust "field"))?, source));
            viewed.then(|| access.field(field!(rust "value"))).flatten()
        }
        _ => None,
    }
}
