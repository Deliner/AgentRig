use crate::structural_lint::source_reading::{Code, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const WRAPPERS: [&str; 3] = ["BufReader", "BufWriter", "LineWriter"];
const SAME: [&str; 19] = [
    "as_mut",
    "as_ref",
    "by_ref",
    "context",
    "expect",
    "get_mut",
    "get_ref",
    "inspect",
    "inspect_err",
    "into_inner",
    "map_err",
    "ok",
    "ok_or",
    "ok_or_else",
    "or_else",
    "try_clone",
    "unwrap",
    "unwrap_or_else",
    "with_context",
];

pub(super) fn handed_on<'a>(value: Node<'a>, source: Code<'_>) -> Vec<Node<'a>> {
    match value.node_name() {
        node!(rust "reference_expression")
        | node!(rust "parenthesized_expression")
        | node!(rust "try_expression")
        | node!(rust "await_expression")
        | node!(rust "else_clause")
        | node!(rust "block") => values(value).pop().into_iter().collect(),
        node!(rust "expression_statement") if !text(value, source).ends_with(';') => values(value),
        node!(rust "if_expression") => [
            value.field(field!(rust "consequence")),
            value.field(field!(rust "alternative")),
        ]
        .into_iter()
        .flatten()
        .collect(),
        node!(rust "match_expression") => value
            .field(field!(rust "body"))
            .map(values)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|arm| arm.field(field!(rust "value")))
            .collect(),
        node!(rust "call_expression") => held(value, source).into_iter().collect(),
        _ => Vec::new(),
    }
}

pub(super) fn called(call: Node<'_>) -> Option<Node<'_>> {
    let direct = call.node_name() == node!(rust "call_expression");
    direct
        .then(|| call.field(field!(rust "function")))
        .flatten()
}

fn held<'a>(call: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let function = called(call)?;
    let argument = values(call.field(field!(rust "arguments"))?).pop();
    let wrapping = wraps(function, source);
    if wrapping {
        return argument;
    }
    let name = text(function.field(field!(rust "field"))?, source);
    let wrapped = name == "map" && argument.is_some_and(|with| wraps(with, source));
    let same = wrapped || SAME.contains(&name);
    same.then(|| function.field(field!(rust "value"))).flatten()
}

fn wraps(function: Node<'_>, source: Code<'_>) -> bool {
    function
        .field(field!(rust "path"))
        .is_some_and(|kind| WRAPPERS.contains(&last_segment(kind, source)))
}
