use super::code::{Code, text};
use grammar_names::{Syntax, node};
use tree_sitter::Node;

pub fn zero_literal(node: Node<'_>, source: Code<'_>) -> bool {
    let value = text(node, source);
    let digits = match node.node_name() {
        node!(rust "integer_literal") => {
            let radix = ["0x", "0o", "0b"]
                .into_iter()
                .find_map(|prefix| value.strip_prefix(prefix));
            radix.unwrap_or(value).split(['u', 'i']).next()
        }
        node!(rust "float_literal") => value.split(['e', 'E', 'f']).next(),
        _ => None,
    };
    digits.is_some_and(|digits| digits.chars().all(|digit| matches!(digit, '0' | '_' | '.')))
}
