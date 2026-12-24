use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub fn declares_only(root: Node<'_>) -> bool {
    let mut cursor = root.walk();
    root.named_children(&mut cursor).all(declaration)
}

fn declaration(node: Node<'_>) -> bool {
    match node.node_name() {
        node!(rust "mod_item") => node.field(field!(rust "body")).is_none(),
        node!(rust "attribute_item")
        | node!(rust "inner_attribute_item")
        | node!(rust "line_comment")
        | node!(rust "block_comment") => true,
        _ => false,
    }
}
