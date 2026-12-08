use grammar_names::{Syntax, node};
use tree_sitter::Node;

// DECISION: D118
pub fn scope_boundary(node: Node<'_>) -> bool {
    matches!(
        node.node_name(),
        node!(rust "closure_expression") | node!(rust "async_block") | node!(rust "function_item")
    )
}
pub fn in_async_context(node: Node<'_>) -> bool {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        let bounded = scope_boundary(ancestor);
        if bounded {
            return asynchronous(ancestor);
        }
        current = ancestor.parent();
    }
    false
}
fn asynchronous(scope: Node<'_>) -> bool {
    let mut cursor = scope.walk();
    let modified = scope
        .children(&mut cursor)
        .filter(|child| child.node_name() == node!(rust "function_modifiers"))
        .any(|modifiers| {
            let mut inner = modifiers.walk();
            modifiers
                .children(&mut inner)
                .any(|token| token.node_name() == node!(rust "async"))
        });
    scope.node_name() == node!(rust "async_block") || modified
}
