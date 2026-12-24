use super::dotted_extension;
use super::eager_fallback;
use super::epsilon_tolerance;
use super::flag_filter;
use super::indexed_array;
use super::max_fallback;
use super::superseded_form;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, in_test_context};
use grammar_names::{Syntax, node};
use tree_sitter::Node;

pub fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    superseded_form::inspect(node, source, output);
    indexed_array::inspect(node, output);
    flag_filter::inspect(node, source, output);
    let Some((reference, symbol)) = form(node, source) else {
        return;
    };
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(reference),
        line: node.start_position().row + 1,
        symbol: symbol.into(),
        actual: 1,
    });
}

pub fn call(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    eager_fallback::inspect(node, source, output);
}

fn form(node: Node<'_>, source: Code<'_>) -> Option<(Reference, &'static str)> {
    match node.node_name() {
        node!(rust "binary_expression") => epsilon_tolerance::inspect(node, source)
            .map(|symbol| (Reference::EpsilonTolerance, symbol))
            .or_else(|| {
                max_fallback::inspect(node, source).map(|symbol| (Reference::MaxFallback, symbol))
            }),
        node!(rust "call_expression") => dotted_extension::inspect(node, source)
            .map(|symbol| (Reference::DottedExtension, symbol)),
        _ => None,
    }
}
