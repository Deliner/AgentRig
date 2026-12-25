use super::imports::{Item, imports};
use crate::structural_lint::source_reading::{Code, last_segment, text, values};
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
const CONDITIONAL: &str = "ensure";
const FAILED_EXIT: &str = "ExitCode::FAILURE";
const SUCCESSFUL_EXIT: &str = "(0)";
const EXITS: [&str; 2] = ["exit", "abort"];
const BOUNDARIES: [NodeName; 2] = [
    node!(rust "closure_expression"),
    node!(rust "function_item"),
];

pub fn enclosing_function(node: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(node.parent(), |ancestor| ancestor.parent())
        .find(|ancestor| ancestor.node_name() == node!(rust "function_item"))
}

pub fn returned_scope(exit: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(exit.parent(), |ancestor| ancestor.parent()).find(|outer| {
        matches!(
            outer.node_name(),
            node!(rust "closure_expression") | node!(rust "async_block")
        )
    })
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
        node!(rust "macro_invocation") => failing_macro(node, source).is_some(),
        node!(rust "call_expression") => constructs(node, "Err", source),
        _ => false,
    }
}

pub fn fails(node: Node<'_>, source: Code<'_>) -> bool {
    match node.node_name() {
        node!(rust "macro_invocation") => failing_macro(node, source).is_some(),
        node!(rust "call_expression") => {
            constructs(node, "Err", source) || exits_failed(node, source)
        }
        node!(rust "scoped_identifier") => text(node, source).ends_with(FAILED_EXIT),
        _ => false,
    }
}

pub fn leaves(node: Node<'_>, source: Code<'_>) -> bool {
    match node.node_name() {
        node!(rust "return_expression") => true,
        node!(rust "macro_invocation") => {
            failing_macro(node, source).is_some_and(|name| name != CONDITIONAL)
        }
        node!(rust "call_expression") => exits(node, source),
        _ => false,
    }
}

fn failing_macro<'a>(node: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    node.field(field!(rust "macro"))
        .map(|name| last_segment(name, source))
        .filter(|name| FAILURES.contains(name))
}

pub fn constructs(call: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let called = call.node_name() == node!(rust "call_expression");
    called
        && call.field(field!(rust "function")).is_some_and(|function| {
            let plain = match function.node_name() {
                node!(rust "generic_function") => function.field(field!(rust "function")),
                _ => Some(function),
            };
            plain.is_some_and(|plain| last_segment(plain, source) == name)
        })
}

fn exits_failed(call: Node<'_>, source: Code<'_>) -> bool {
    let successful = call
        .field(field!(rust "arguments"))
        .is_some_and(|code| text(code, source) == SUCCESSFUL_EXIT);
    exits(call, source) && !successful
}

fn exits(call: Node<'_>, source: Code<'_>) -> bool {
    let Some(function) = call.field(field!(rust "function")) else {
        return false;
    };
    let item = Item {
        module: "process",
        name: last_segment(function, source),
    };
    let called = match function.node_name() {
        node!(rust "identifier") => imports(function, &item, source),
        node!(rust "scoped_identifier") => function
            .field(field!(rust "path"))
            .is_some_and(|path| last_segment(path, source) == item.module),
        _ => false,
    };
    called && EXITS.contains(&item.name)
}
