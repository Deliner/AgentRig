use super::call_syntax::{method, sole_argument};
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, text};
use grammar_names::{Syntax, field, node};
use std::iter::successors;
use tree_sitter::Node;

// DECISION: D177
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let form = match node.node_name() {
        node!(rust "call_expression") => trimmed(node, source).or_else(|| filled(node, source)),
        node!(rust "type_identifier") => {
            (text(node, source) == "Infallible").then_some("Infallible -> !")
        }
        _ => None,
    };
    let Some(form) = form else {
        return;
    };
    output.push(Measurement {
        kind: Kind::Reference(Reference::SupersededForm),
        line: node.start_position().row + 1,
        symbol: form.into(),
        actual: 1,
    });
}
fn trimmed(call: Node<'_>, source: Code<'_>) -> Option<&'static str> {
    let (name, stripped) = method(call, source)?;
    let fallback = name == "unwrap_or";
    let argument = fallback.then(|| sole_argument(call)).flatten()?;
    let (strip, receiver) = method(stripped, source)?;
    let form = match strip {
        "strip_prefix" => "strip_prefix(p).unwrap_or(x) -> trim_prefix(p)",
        "strip_suffix" => "strip_suffix(p).unwrap_or(x) -> trim_suffix(p)",
        _ => return None,
    };
    let borrowed = argument.node_name() == node!(rust "reference_expression");
    let operand = borrowed
        .then(|| argument.field(field!(rust "value")))
        .flatten()
        .unwrap_or(argument);
    let same = text(operand, source) == text(receiver, source);
    same.then_some(form)
}
fn filled(call: Node<'_>, source: Code<'_>) -> Option<&'static str> {
    let function = call.field(field!(rust "function"))?;
    let turbofish = function.node_name() == node!(rust "generic_function");
    let (access, target) = if turbofish {
        let arguments = function.field(field!(rust "type_arguments"))?;
        (
            function.field(field!(rust "function"))?,
            arguments.named_child(0)?,
        )
    } else {
        let bound = call
            .parent()
            .filter(|parent| parent.node_name() == node!(rust "let_declaration"))
            .and_then(|binding| binding.field(field!(rust "type")));
        (function, bound.or_else(|| returned(call))?)
    };
    let collected = access
        .field(field!(rust "field"))
        .map(|field| text(field, source));
    let vector = target.node_name() == node!(rust "generic_type")
        && target
            .field(field!(rust "type"))
            .is_some_and(|name| text(name, source).rsplit("::").next() == Some("Vec"));
    let into_vector = collected == Some("collect") && vector;
    let mapped = into_vector
        .then(|| access.field(field!(rust "value")))
        .flatten()?;
    let (name, range) = method(mapped, source)?;
    let indexed = name == "map" && sole_argument(mapped).is_some() && from_zero(range, source);
    indexed.then_some("(0..n).map(f).collect() -> Vec::from_fn(n, f)")
}
// DECISION: D178
fn returned(call: Node<'_>) -> Option<Node<'_>> {
    let parent = call.parent()?;
    let owner = match parent.node_name() {
        node!(rust "return_expression") => {
            successors(parent.parent(), Node::parent).find(|node| callable(*node))
        }
        node!(rust "block") => parent
            .parent()
            .filter(|owner| callable(*owner) && owner.field(field!(rust "body")) == Some(parent)),
        _ => None,
    };
    owner?.field(field!(rust "return_type"))
}
fn callable(node: Node<'_>) -> bool {
    matches!(
        node.node_name(),
        node!(rust "function_item") | node!(rust "closure_expression")
    )
}
fn from_zero(parenthesized: Node<'_>, source: Code<'_>) -> bool {
    let Some(range) = parenthesized
        .named_child(0)
        .filter(|_| parenthesized.node_name() == node!(rust "parenthesized_expression"))
        .filter(|inner| {
            inner.node_name() == node!(rust "range_expression") && inner.named_child_count() == 2
        })
    else {
        return false;
    };
    let exclusive = range
        .child(1)
        .is_some_and(|operator| operator.node_name() == node!(rust ".."));
    let zero = range.named_child(0).is_some_and(|start| {
        start.node_name() == node!(rust "integer_literal")
            && matches!(text(start, source), "0" | "0usize")
    });
    exclusive && zero
}
