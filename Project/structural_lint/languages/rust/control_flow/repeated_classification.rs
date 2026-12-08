use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{ControlFlow, Kind};
use crate::structural_lint::source_reading::{Code, last_segment, text};
use grammar_names::{Syntax, field, node};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

// DECISION: D206
const LEAST_VARIANTS: usize = 3;

// DECISION: D206
pub(super) fn inspect(expression: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(symbol) = classification(expression, source) else {
        return;
    };
    output.push(Measurement {
        kind: Kind::ControlFlow(ControlFlow::RepeatedClassification),
        line: expression.start_position().row + 1,
        symbol,
        actual: 1,
    });
}
fn classification(expression: Node<'_>, source: Code<'_>) -> Option<String> {
    let block = expression.field(field!(rust "body"))?;
    let mut cursor = block.walk();
    let mut sides: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for arm in block
        .named_children(&mut cursor)
        .filter(|arm| arm.node_name() == node!(rust "match_arm"))
    {
        let pattern = arm.field(field!(rust "pattern"))?;
        let unguarded = pattern.field(field!(rust "condition")).is_none();
        let value = arm
            .field(field!(rust "value"))
            .filter(|value| unguarded && value.node_name() == node!(rust "boolean_literal"))?;
        let paths = variants(pattern.named_child(0)?, source)?;
        sides.entry(text(value, source)).or_default().extend(paths);
    }
    let named: usize = sides.values().map(BTreeSet::len).sum();
    let classified = sides.len() == 2 && named >= LEAST_VARIANTS;
    classified.then(|| {
        let arms: Vec<_> = sides
            .iter()
            .map(|(result, paths)| {
                let alternatives: Vec<_> = paths.iter().map(String::as_str).collect();
                format!("{} => {result}", alternatives.join(" | "))
            })
            .collect();
        arms.join(", ")
    })
}
fn variants(pattern: Node<'_>, source: Code<'_>) -> Option<Vec<String>> {
    match pattern.node_name() {
        node!(rust "scoped_identifier") => {
            let owner = last_segment(pattern.field(field!(rust "path"))?, source);
            let name = text(pattern.field(field!(rust "name"))?, source);
            Some(vec![format!("{owner}::{name}")])
        }
        node!(rust "or_pattern") => {
            let mut cursor = pattern.walk();
            let alternatives: Option<Vec<_>> = pattern
                .named_children(&mut cursor)
                .map(|alternative| variants(alternative, source))
                .collect();
            alternatives.map(|nested| nested.concat())
        }
        _ => None,
    }
}
