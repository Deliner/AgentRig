use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Structure};
use crate::structural_lint::source_reading::{Code, ENTRY_FILES, attributed, test_marker, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D224
pub(super) fn inspect(attribute: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let first = test_marker(attribute, source) && !attributed(attribute, source, test_marker);
    let Some(item) = first.then(|| decorated(attribute)).flatten() else {
        return;
    };
    let nested = std::iter::successors(item.parent(), Node::parent)
        .any(|outer| attributed(outer, source, test_marker));
    if nested {
        return;
    }
    let declaration =
        item.node_name() == node!(rust "mod_item") && item.field(field!(rust "body")).is_none();
    let entry = source
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| ENTRY_FILES.contains(&name));
    let declared = declaration && entry;
    if declared {
        return;
    }
    let symbol = item.field(field!(rust "name")).map_or_else(
        || item.node_name().to_string(),
        |name| text(name, source).to_string(),
    );
    output.push(Measurement {
        kind: Kind::Structure(Structure::TestInCodeFile),
        line: item.start_position().row + 1,
        symbol,
        actual: 1,
    });
}
fn decorated(attribute: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(attribute.next_named_sibling(), Node::next_named_sibling).find(|node| {
        !matches!(
            node.node_name(),
            node!(rust "attribute_item") | node!(rust "line_comment") | node!(rust "block_comment")
        )
    })
}
