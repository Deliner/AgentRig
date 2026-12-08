use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Ownership};
use crate::structural_lint::source_reading::{Code, descendants, in_test_context, text, type_name};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const GUARDS: &[&str] = &[
    "MutexGuard",
    "RwLockReadGuard",
    "RwLockWriteGuard",
    "Ref",
    "RefMut",
];

// DECISION: D166
pub(super) fn inspect(function: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let mut cursor = function.walk();
    let visible = function
        .children(&mut cursor)
        .any(|child| child.node_name() == node!(rust "visibility_modifier"));
    let Some(returned) = visible
        .then(|| function.field(field!(rust "return_type")))
        .flatten()
    else {
        return;
    };
    let guarded = descendants(returned).into_iter().any(|node| {
        node.node_name() == node!(rust "generic_type")
            && type_name(node, source).is_some_and(|name| GUARDS.contains(&name))
    });
    let allowed = !guarded || in_test_context(function, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Ownership(Ownership::ExposedGuard),
        line: function.start_position().row + 1,
        symbol: function
            .field(field!(rust "name"))
            .map_or("", |name| text(name, source))
            .into(),
        actual: 1,
    });
}
