use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Ownership};
use crate::structural_lint::source_reading::{Code, in_test_context, text};
use grammar_names::{Syntax, field};
use tree_sitter::Node;

// DECISION: D102
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(function) = node.field(field!(rust "function")) else {
        return;
    };
    let other = callee(function, source) != "remove_dir_all";
    if other {
        return;
    }
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Ownership(Ownership::RecursiveDeletion),
        line: node.start_position().row + 1,
        symbol: "remove_dir_all".into(),
        actual: 1,
    });
}
fn callee<'a>(function: Node<'_>, source: Code<'a>) -> &'a str {
    let named = function
        .field(field!(rust "field"))
        .or_else(|| function.field(field!(rust "name")))
        .unwrap_or(function);
    text(named, source)
}
