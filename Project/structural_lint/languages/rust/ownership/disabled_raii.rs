use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Ownership};
use crate::structural_lint::source_reading::{Code, in_test_context, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;
// DECISION: D092
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(function) = node.field(field!(rust "function")) else {
        return;
    };
    let Some(symbol) = raii_marker(function, source) else {
        return;
    };
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Ownership(Ownership::DisabledRaii),
        line: node.start_position().row + 1,
        symbol: symbol.into(),
        actual: 1,
    });
}
fn raii_marker<'a>(function: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    if let Some(field) = function.field(field!(rust "field")) {
        let method = field.node_name() == node!(rust "field_identifier");
        let name = text(field, source);
        let consumes = method && matches!(name, "keep" | "into_path");
        return consumes.then_some(name);
    }
    let unscoped = function.node_name() != node!(rust "scoped_identifier");
    if unscoped {
        return None;
    }
    let mut segments = text(function, source).rsplit("::");
    let last = segments.next()?;
    let prior = segments.next()?;
    match (prior, last) {
        ("mem", "forget") => Some("forget"),
        ("ManuallyDrop", "new") => Some("ManuallyDrop"),
        ("Box", "leak") => Some("leak"),
        _ => None,
    }
}
