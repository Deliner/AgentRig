use super::module_location::ModuleLocation;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Structure};
use crate::structural_lint::source_reading::{Code, attributed, in_test_context, test_marker};
use grammar_names::{Syntax, field};
use tree_sitter::Node;

pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let inline = node.field(field!(rust "body")).is_some();
    if inline {
        return;
    }
    let Some(location) = ModuleLocation::of(node, source) else {
        return;
    };
    let gated = attributed(node, source, test_marker) || in_test_context(node, source);
    let misplaced = gated && !location.names_tests();
    if misplaced {
        output.push(Measurement {
            kind: Kind::Structure(Structure::TestPlacement),
            line: node.start_position().row + 1,
            symbol: location.symbol().into(),
            actual: 1,
        });
    }
}
