use crate::structural_lint::rule_identities::{Kind, Measurement, Reference};
use crate::structural_lint::source_reading::{Code, in_debug_only_context, in_test_context, text};
use grammar_names::{Syntax, field};
use tree_sitter::Node;

pub(super) fn debug_macro(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(path) = node.field(field!(rust "macro")) else {
        return;
    };
    let debug = text(path, source) == "dbg";
    if debug {
        output.push(Measurement {
            kind: Kind::Reference(Reference::DebugArtifact),
            line: node.start_position().row + 1,
            symbol: "dbg".into(),
            actual: 1,
        });
    }
}

pub(super) fn assertion_macro(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(path) = node.field(field!(rust "macro")) else {
        return;
    };
    let name = text(path, source);
    let debug = matches!(name, "debug_assert" | "debug_assert_eq" | "debug_assert_ne");
    let gated =
        matches!(name, "assert" | "assert_eq" | "assert_ne") && in_debug_only_context(node, source);
    let assertion = debug || gated;
    if assertion {
        report_assertion(node, source, name, output);
    }
}

fn report_assertion(node: Node<'_>, source: Code<'_>, symbol: &str, output: &mut Vec<Measurement>) {
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(Reference::DebugAssertion),
        line: node.start_position().row + 1,
        symbol: symbol.into(),
        actual: 1,
    });
}
