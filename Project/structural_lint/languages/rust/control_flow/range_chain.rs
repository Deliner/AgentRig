use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{ControlFlow, Kind};
use crate::structural_lint::source_reading::{Code, in_test_context, text};
use grammar_names::{Syntax, field, node};
use std::collections::BTreeMap;
use tree_sitter::Node;

// DECISION: D156
pub(super) fn chain(branch: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let continuation = branch
        .parent()
        .is_some_and(|parent| parent.node_name() == node!(rust "else_clause"));
    if continuation {
        return;
    }
    let mut subjects = Vec::new();
    let mut current = Some(branch);
    while let Some(link) = current {
        subjects.push(
            link.field(field!(rust "condition"))
                .and_then(|condition| bounded(condition, source)),
        );
        current = link
            .field(field!(rust "alternative"))
            .and_then(|alternative| alternative.named_child(0))
            .filter(|next| next.node_name() == node!(rust "if_expression"));
    }
    let first = subjects.first().cloned().flatten();
    let ranged =
        subjects.len() > 1 && first.is_some() && subjects.iter().all(|subject| *subject == first);
    if ranged {
        report(branch, source, output);
    }
}
// DECISION: D156
pub(super) fn guards(expression: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(block) = expression.field(field!(rust "body")) else {
        return;
    };
    let mut cursor = block.walk();
    let mut counts = BTreeMap::new();
    let subjects = block
        .named_children(&mut cursor)
        .filter_map(|arm| arm.field(field!(rust "pattern")))
        .filter_map(|pattern| pattern.field(field!(rust "condition")))
        .filter_map(|condition| bounded(condition, source));
    for subject in subjects {
        *counts.entry(subject).or_insert(0_usize) += 1;
    }
    let ranged = counts.values().any(|count| *count > 1);
    if ranged {
        report(expression, source, output);
    }
}
fn report(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::ControlFlow(ControlFlow::RangeChain),
        line: node.start_position().row + 1,
        symbol: node.node_name().to_string(),
        actual: 1,
    });
}
fn bounded(condition: Node<'_>, source: Code<'_>) -> Option<String> {
    let ordering = condition.node_name() == node!(rust "binary_expression")
        && condition
            .field(field!(rust "operator"))
            .is_some_and(|operator| matches!(text(operator, source), "<" | "<=" | ">" | ">="));
    let left = ordering
        .then(|| condition.field(field!(rust "left")))
        .flatten()?;
    let right = condition.field(field!(rust "right"))?;
    let subject = match (literal(left, source), literal(right, source)) {
        (true, false) => right,
        (false, true) => left,
        _ => return None,
    };
    Some(text(subject, source).split_whitespace().collect())
}
fn literal(node: Node<'_>, source: Code<'_>) -> bool {
    match node.node_name() {
        node!(rust "integer_literal") => true,
        node!(rust "unary_expression") => {
            let negative = text(node, source).starts_with('-');
            negative
                && node
                    .named_child(0)
                    .is_some_and(|inner| literal(inner, source))
        }
        _ => false,
    }
}
