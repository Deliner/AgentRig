use super::code::{Code, descendants, text};
use grammar_names::{Syntax, node};
use std::iter::successors;
use tree_sitter::Node;

pub fn attributed(
    item: Node<'_>,
    source: Code<'_>,
    marked: impl Fn(Node<'_>, Code<'_>) -> bool,
) -> bool {
    let mut sibling = item.prev_named_sibling();
    while let Some(node) = sibling {
        let marker = node.node_name() == node!(rust "attribute_item") && marked(node, source);
        if marker {
            return true;
        }
        let stop = !is_decoration(node);
        if stop {
            return false;
        }
        sibling = node.prev_named_sibling();
    }
    false
}
pub fn decorated(attribute: Node<'_>) -> Option<Node<'_>> {
    successors(attribute.next_named_sibling(), Node::next_named_sibling)
        .find(|node| !is_decoration(*node))
}
fn is_decoration(node: Node<'_>) -> bool {
    matches!(
        node.node_name(),
        node!(rust "attribute_item") | node!(rust "line_comment") | node!(rust "block_comment")
    )
}
pub fn listed(attribute_item: Node<'_>, source: Code<'_>, head: &str, wanted: &[&str]) -> bool {
    descendants(attribute_item).into_iter().any(|node| {
        let named = node.node_name() == node!(rust "identifier") && text(node, source) == head;
        named
            && node
                .next_named_sibling()
                .filter(|list| list.node_name() == node!(rust "token_tree"))
                .is_some_and(|list| {
                    descendants(list).into_iter().any(|token| {
                        token.node_name() == node!(rust "identifier")
                            && wanted.contains(&text(token, source))
                    })
                })
    })
}
pub fn derives(item: Node<'_>, source: Code<'_>, wanted: &[&str]) -> bool {
    attributed(item, source, |attribute, source| {
        listed(attribute, source, "derive", wanted)
    })
}
pub fn attribute_path(node: Node<'_>) -> Option<Node<'_>> {
    node.named_children(&mut node.walk())
        .find(|child| child.node_name() == node!(rust "attribute"))?
        .named_child(0)
}
