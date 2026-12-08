use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, text};
use grammar_names::{NodeName, Syntax, node};
use tree_sitter::Node;

// DECISION: D065
// DECISION: D103
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    if let Some(symbol) = site(node) {
        report(node, symbol, output);
    }
    let tree = matches!(
        node.node_name(),
        node!(rust "token_tree") | node!(rust "token_repetition")
    );
    let plain = !tree;
    if plain {
        return;
    }
    let mut cursor = node.walk();
    for token in node.children(&mut cursor).filter(|child| {
        child.node_name() == node!(rust "unsafe") && !attribute_opener(*child, source)
    }) {
        report(token, "unsafe", output);
    }
}
fn attribute_opener(token: Node<'_>, source: Code<'_>) -> bool {
    let previous = token.prev_sibling().map(|node| node.node_name());
    let head = token.parent().and_then(|tree| tree.prev_sibling());
    let hashed = head.is_some_and(|hash| hash.node_name() == node!(rust "#"));
    let direct = hashed && previous == Some(node!(rust "["));
    let conditional = head.is_some_and(|name| text(name, source) == "cfg_attr");
    let argument = conditional && previous == Some(node!(rust ","));
    let arguments = token
        .next_sibling()
        .and_then(|next| next.child(0))
        .is_some_and(|open| open.node_name() == node!(rust "("));
    let positioned = direct || argument;
    positioned && arguments
}
fn site(node: Node<'_>) -> Option<&'static str> {
    match node.node_name() {
        node!(rust "unsafe_block") => Some("unsafe"),
        node!(rust "impl_item") | node!(rust "trait_item") => {
            keyword(node, node!(rust "unsafe")).then_some("unsafe")
        }
        node!(rust "function_item") | node!(rust "function_signature_item") => modifiers(node)
            .is_some_and(|modifiers| keyword(modifiers, node!(rust "unsafe")))
            .then_some("unsafe"),
        node!(rust "static_item") => {
            keyword(node, node!(rust "mutable_specifier")).then_some("static mut")
        }
        _ => None,
    }
}
fn modifiers(node: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|child| child.node_name() == node!(rust "function_modifiers"))
}
fn keyword(node: Node<'_>, kind: NodeName) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .any(|child| child.node_name() == kind)
}
fn report(node: Node<'_>, symbol: &str, output: &mut Vec<Measurement>) {
    output.push(Measurement {
        kind: Kind::Reference(Reference::UnsafeJustification),
        line: node.start_position().row + 1,
        symbol: symbol.into(),
        actual: 1,
    });
}
