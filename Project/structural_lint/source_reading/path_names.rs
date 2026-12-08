use super::code::{Code, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub fn last_segment<'a>(path: Node<'_>, source: Code<'a>) -> &'a str {
    if let Some(name) = path.field(field!(rust "name")) {
        return text(name, source);
    }
    text(path, source)
}
pub fn type_name<'a>(node: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    match node.node_name() {
        node!(rust "generic_type") => type_name(node.field(field!(rust "type"))?, source),
        _ => plain_name(node, source),
    }
}
pub fn plain_name<'a>(node: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    match node.node_name() {
        node!(rust "type_identifier") => Some(text(node, source)),
        node!(rust "scoped_type_identifier") => {
            Some(text(node.field(field!(rust "name"))?, source))
        }
        _ => None,
    }
}
