use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, in_test_context, text};
use grammar_names::{FieldName, Syntax, field, node};
use tree_sitter::Node;

// DECISION: D100
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let pair = segment(node, field!(rust "path")) && segment(node, field!(rust "name"));
    let single = !pair;
    if single {
        return;
    }
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    let reached = node
        .parent()
        .and_then(|parent| parent.field(field!(rust "name")))
        .map_or("super::super", |name| text(name, source));
    output.push(Measurement {
        kind: Kind::Reference(Reference::SuperSuperReach),
        line: node.start_position().row + 1,
        symbol: reached.into(),
        actual: 1,
    });
}
fn segment(node: Node<'_>, name: FieldName) -> bool {
    node.field(name)
        .is_some_and(|child| child.node_name() == node!(rust "super"))
}
