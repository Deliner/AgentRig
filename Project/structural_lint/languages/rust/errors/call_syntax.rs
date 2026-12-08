use crate::structural_lint::source_reading::{Code, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn method_receiver<'a>(
    call: Node<'a>,
    method: &str,
    source: Code<'_>,
) -> Option<Node<'a>> {
    let bare = call.node_name() == node!(rust "call_expression")
        && call
            .field(field!(rust "arguments"))
            .is_some_and(|arguments| arguments.named_child_count() == 0);
    let function = bare
        .then(|| call.field(field!(rust "function")))
        .flatten()?;
    let named = function
        .field(field!(rust "field"))
        .is_some_and(|field| text(field, source) == method);
    named
        .then(|| function.field(field!(rust "value")))
        .flatten()
}
