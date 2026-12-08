use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{ControlFlow, Kind};
use crate::structural_lint::source_reading::{Code, in_test_context, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D155
// DECISION: D210
pub(super) fn inspect(binary: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let subtraction = binary
        .field(field!(rust "operator"))
        .is_some_and(|operator| text(operator, source) == "-");
    let Some(method) = subtraction
        .then(|| binary.field(field!(rust "left")))
        .flatten()
        .and_then(|left| counted(left, source))
    else {
        return;
    };
    let allowed = in_test_context(binary, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::ControlFlow(ControlFlow::LengthSubtraction),
        line: binary.start_position().row + 1,
        symbol: method.into(),
        actual: 1,
    });
}
fn counted<'a>(operand: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    length(operand, source).or_else(|| length(sole_argument(operand)?, source))
}
fn sole_argument(call: Node<'_>) -> Option<Node<'_>> {
    let arguments = call.field(field!(rust "arguments"))?;
    let single = arguments.named_child_count() == 1;
    single.then(|| arguments.named_child(0)).flatten()
}
fn length<'a>(call: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let nullary = call.node_name() == node!(rust "call_expression")
        && call
            .field(field!(rust "arguments"))
            .is_some_and(|arguments| arguments.named_child_count() == 0);
    let field = call
        .field(field!(rust "function"))
        .filter(|function| nullary && function.node_name() == node!(rust "field_expression"))?
        .field(field!(rust "field"))?;
    let name = text(field, source);
    matches!(name, "len" | "count" | "count_ones" | "count_zeros").then_some(name)
}
