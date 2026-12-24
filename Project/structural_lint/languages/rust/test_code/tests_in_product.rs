use super::module_location::ModuleLocation;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Structure};
use crate::structural_lint::source_reading::{Code, attributed, in_test_context, test_marker};
use tree_sitter::Node;

pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(location) = ModuleLocation::of(node, source) else {
        return;
    };
    let gated = attributed(node, source, test_marker) || in_test_context(node, source);
    let compiled = location.names_tests() && !gated;
    if compiled {
        output.push(Measurement {
            kind: Kind::Structure(Structure::TestsInProduct),
            line: node.start_position().row + 1,
            symbol: location.symbol().into(),
            actual: 1,
        });
    }
}
