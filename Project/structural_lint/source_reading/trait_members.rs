use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub fn trait_impl_member(item: Node<'_>) -> bool {
    item.parent()
        .and_then(|list| list.parent())
        .is_some_and(|owner| {
            owner.node_name() == node!(rust "impl_item")
                && owner.field(field!(rust "trait")).is_some()
        })
}
