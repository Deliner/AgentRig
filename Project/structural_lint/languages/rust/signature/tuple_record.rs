use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Signature};
use crate::structural_lint::source_reading::{
    Code, Project, foreign_signature, in_test_context, text,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D088
// DECISION: D101
// DECISION: D229
pub(super) fn record_signature(
    node: Node<'_>,
    source: Code<'_>,
    project: &dyn Project,
    output: &mut Vec<Measurement>,
) {
    let named = matches!(
        node.node_name(),
        node!(rust "function_item") | node!(rust "function_signature_item")
    );
    let tuple = annotations(node).any(|annotation| {
        let top = named && annotation.node_name() == node!(rust "tuple_type");
        top || nested_record(annotation, source)
    });
    let plain = !tuple;
    if plain {
        return;
    }
    let allowed = in_test_context(node, source) || foreign_signature(node, source, project);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Signature(Signature::TupleAsRecord),
        line: node.start_position().row + 1,
        symbol: "signature".into(),
        actual: 1,
    });
}
fn annotations<'a>(node: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    let parameters = node
        .field(field!(rust "parameters"))
        .into_iter()
        .flat_map(|parameters| {
            let mut cursor = parameters.walk();
            parameters
                .named_children(&mut cursor)
                .filter_map(|parameter| parameter.field(field!(rust "type")))
                .collect::<Vec<_>>()
        });
    parameters.chain(node.field(field!(rust "return_type")))
}
fn nested_record(node: Node<'_>, source: Code<'_>) -> bool {
    let container = matches!(
        node.node_name(),
        node!(rust "generic_type") | node!(rust "array_type")
    );
    if container {
        return contained_record(node, source);
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .any(|child| nested_record(child, source))
}
fn contained_record(node: Node<'_>, source: Code<'_>) -> bool {
    let record = node.node_name() == node!(rust "tuple_type") && unnamed_record(node, source);
    if record {
        return true;
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .any(|child| contained_record(child, source))
}
fn unnamed_record(tuple: Node<'_>, source: Code<'_>) -> bool {
    let mut cursor = tuple.walk();
    tuple.named_child_count() >= 3
        && tuple
            .named_children(&mut cursor)
            .any(|element| scalar(element, source))
}
fn scalar(node: Node<'_>, source: Code<'_>) -> bool {
    match node.node_name() {
        node!(rust "primitive_type") => true,
        node!(rust "type_identifier") => text(node, source) == "String",
        node!(rust "reference_type") => node
            .field(field!(rust "type"))
            .is_some_and(|inner| inner.node_name() == node!(rust "primitive_type")),
        _ => false,
    }
}
