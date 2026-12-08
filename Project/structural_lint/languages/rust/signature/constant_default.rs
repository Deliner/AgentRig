use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Signature};
use crate::structural_lint::source_reading::{Code, descendants, in_test_context, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D156
pub(super) fn inspect(definition: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(list) = definition.field(field!(rust "body")) else {
        return;
    };
    let mut cursor = list.walk();
    let defaults = list
        .named_children(&mut cursor)
        .filter(|item| item.node_name() == node!(rust "function_item"));
    for function in defaults {
        let Some(body) = function.field(field!(rust "body")) else {
            continue;
        };
        let mut statements = body.walk();
        let empty = !body
            .named_children(&mut statements)
            .any(|statement| !statement.is_extra());
        let receiving = descendants(body)
            .into_iter()
            .any(|node| node.node_name() == node!(rust "self"));
        let trivial = empty || receiving;
        let allowed = trivial || in_test_context(function, source);
        if allowed {
            continue;
        }
        output.push(Measurement {
            kind: Kind::Signature(Signature::ConstantDefault),
            line: function.start_position().row + 1,
            symbol: function
                .field(field!(rust "name"))
                .map_or("", |name| text(name, source))
                .into(),
            actual: 1,
        });
    }
}
