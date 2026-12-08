use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Signature};
use crate::structural_lint::source_reading::{Code, in_test_context, text, trait_impl_member};
use grammar_names::{Syntax, field, node};
use std::collections::BTreeSet;
use tree_sitter::Node;

// DECISION: D156
pub(super) fn parameters(function: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(parameters) = function.field(field!(rust "parameters")) else {
        return;
    };
    let mut cursor = parameters.walk();
    let types: Vec<_> = parameters
        .named_children(&mut cursor)
        .filter(|parameter| parameter.node_name() == node!(rust "parameter"))
        .filter(|parameter| {
            parameter
                .field(field!(rust "pattern"))
                .is_none_or(|pattern| pattern.node_name() != node!(rust "self"))
        })
        .filter_map(|parameter| parameter.field(field!(rust "type")))
        .collect();
    let exempt = trait_impl_member(function) || !repeated(&types, source);
    if exempt {
        return;
    }
    report(function, source, Signature::SameTypeParameters, output);
}
// DECISION: D156
// DECISION: D166
pub(super) fn positions(item: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(body) = item
        .field(field!(rust "body"))
        .filter(|body| body.node_name() == node!(rust "ordered_field_declaration_list"))
    else {
        return;
    };
    let types = body.fields(field!(rust "type"));
    let duplicated = repeated(&types, source);
    if duplicated {
        report(item, source, Signature::SameTypePositions, output);
    }
    let flagged = types.len() > 1
        && types
            .iter()
            .any(|annotation| text(*annotation, source) == "bool");
    if flagged {
        report(item, source, Signature::PositionalFlag, output);
    }
}
fn report(item: Node<'_>, source: Code<'_>, kind: Signature, output: &mut Vec<Measurement>) {
    let allowed = in_test_context(item, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Signature(kind),
        line: item.start_position().row + 1,
        symbol: item
            .field(field!(rust "name"))
            .map_or("", |name| text(name, source))
            .into(),
        actual: 1,
    });
}
fn repeated(types: &[Node<'_>], source: Code<'_>) -> bool {
    let mut seen = BTreeSet::new();
    types
        .iter()
        .any(|annotation| !seen.insert(tokens(*annotation, source)))
}
fn tokens(node: Node<'_>, source: Code<'_>) -> String {
    text(node, source).split_whitespace().collect()
}
