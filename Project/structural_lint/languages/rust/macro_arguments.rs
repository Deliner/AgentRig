use super::justified_sites;
use super::ownership;
use super::std_forms;
use crate::structural_lint::languages::neutral_metrics::reparse;
use crate::structural_lint::rule_identities::{Kind, Measurement, Reference};
use crate::structural_lint::source_reading::{Code, in_test_context};
use grammar_names::{Syntax, node};
use tree_sitter::Node;

// DECISION: D094
pub(super) fn macro_body(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let exempt = in_test_context(node, source);
    if exempt {
        return;
    }
    let scoped = fragment_measurements(node, source);
    output.extend(scoped.into_iter().filter(|measurement| {
        let panic = measurement.kind == Kind::Reference(Reference::PanicPath);
        !(panic && justified_sites::clippy_allowed(node, source, &measurement.symbol))
    }));
}

fn fragment_measurements(node: Node<'_>, source: Code<'_>) -> Vec<Measurement> {
    let mut cursor = node.walk();
    let Some(tree) = node
        .children(&mut cursor)
        .find(|child| child.node_name() == node!(rust "token_tree"))
    else {
        return Vec::new();
    };
    let span = tree.end_byte().saturating_sub(tree.start_byte());
    let empty = span < 2;
    if empty {
        return Vec::new();
    }
    let Some(inner) = source
        .as_str()
        .get(tree.start_byte() + 1..tree.end_byte() - 1)
    else {
        return Vec::new();
    };
    let fragment = ["fn probe(){call(", inner, ")}"].concat();
    let Some(parsed) = reparse(std::path::Path::new("macro.rs"), &fragment) else {
        return Vec::new();
    };
    let root = parsed.root_node();
    let mut scoped = Vec::new();
    scan_fragment(root, Code::new(source.path(), &fragment), &mut scoped);
    for measurement in &mut scoped {
        measurement.line += tree.start_position().row;
    }
    scoped
}

fn scan_fragment(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    match node.node_name() {
        node!(rust "call_expression") => {
            justified_sites::panic_call(node, source, output);
            std_forms::call(node, source, output);
            ownership::call(node, source, output);
        }
        node!(rust "macro_invocation") => justified_sites::panic_macro(node, source, output),
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        scan_fragment(child, source, output);
    }
}
