use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Signature};
use crate::structural_lint::source_reading::{Code, derives, in_test_context, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D155
pub(super) fn inspect(definition: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(body) = definition.field(field!(rust "body")) else {
        return;
    };
    let mut cursor = body.walk();
    let variants: Vec<_> = body
        .named_children(&mut cursor)
        .filter(|child| child.node_name() == node!(rust "enum_variant"))
        .collect();
    let implicit = variants.len() > 1
        && variants
            .iter()
            .any(|variant| variant.field(field!(rust "value")).is_none());
    let ordered = implicit && derives(definition, source, &["PartialOrd", "Ord"]);
    let exempt = !ordered || in_test_context(definition, source);
    if exempt {
        return;
    }
    output.push(Measurement {
        kind: Kind::Signature(Signature::ImplicitOrder),
        line: definition.start_position().row + 1,
        symbol: definition
            .field(field!(rust "name"))
            .map_or("", |name| text(name, source))
            .into(),
        actual: 1,
    });
}
