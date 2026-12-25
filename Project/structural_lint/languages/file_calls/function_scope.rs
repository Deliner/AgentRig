use crate::structural_lint::source_reading::{Code, last_segment, values};
use grammar_names::{NodeName, Syntax, field, node};
use tree_sitter::Node;

const FAILURES: [&str; 6] = [
    "bail",
    "ensure",
    "panic",
    "unreachable",
    "todo",
    "unimplemented",
];
const BOUNDARIES: [NodeName; 2] = [
    node!(rust "closure_expression"),
    node!(rust "function_item"),
];

pub fn enclosing_function(node: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(node.parent(), |ancestor| ancestor.parent())
        .find(|ancestor| ancestor.node_name() == node!(rust "function_item"))
}

pub fn own_nodes(node: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        let inner = values(current)
            .into_iter()
            .filter(|child| !BOUNDARIES.contains(&child.node_name()));
        pending.extend(inner);
        found.push(current);
    }
    found
}

pub fn ends_in_failure(node: Node<'_>, source: Code<'_>) -> bool {
    match node.node_name() {
        node!(rust "try_expression") => true,
        node!(rust "macro_invocation") => node
            .field(field!(rust "macro"))
            .is_some_and(|name| FAILURES.contains(&last_segment(name, source))),
        node!(rust "call_expression") => node
            .field(field!(rust "function"))
            .is_some_and(|function| last_segment(function, source) == "Err"),
        _ => false,
    }
}
