use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, attributed, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D098
const SUPPRESSIONS: &[&str] = &["allow", "expect", "ignore"];
const CONDITIONS: &[&str] = &["cfg", "cfg_attr"];
const CONDITION_MACROS: &[&str] = &["cfg", "cfg_select"];
const CLIPPY: &str = "clippy";

pub(super) fn attribute(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let name = suppression(node, source).or_else(|| hiding_attribute(node, source));
    output.extend(name.map(|name| silencing(node, name)));
}
pub(super) fn condition_macro(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(path) = node.field(field!(rust "macro")) else {
        return;
    };
    let name = text(path, source).rsplit("::").next();
    let conditional = name.is_some_and(|name| CONDITION_MACROS.contains(&name));
    let hiding = conditional && names_clippy(node, source);
    output.extend(hiding.then(|| silencing(node, CLIPPY)));
}
pub(super) fn condition_tokens(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let holds_no_tokens = !matches!(
        node.node_name(),
        node!(rust "token_tree") | node!(rust "token_repetition")
    );
    if holds_no_tokens {
        return;
    }
    let mut cursor = node.walk();
    let hiding = node.children(&mut cursor).filter(|token| {
        let name = text(*token, source);
        let condition = CONDITIONS.contains(&name) || CONDITION_MACROS.contains(&name);
        condition && arguments(*token).is_some_and(|tree| names_clippy(tree, source))
    });
    output.extend(hiding.map(|token| silencing(token, CLIPPY)));
}
fn silencing(node: Node<'_>, name: &str) -> Measurement {
    let kind = match name {
        "ignore" => Kind::Reference(Reference::DisabledTest),
        _ => Kind::Reference(Reference::AllowJustification),
    };
    Measurement {
        kind,
        line: node.start_position().row + 1,
        symbol: name.into(),
        actual: 1,
    }
}
fn hiding_attribute(node: Node<'_>, source: Code<'_>) -> Option<&'static str> {
    let attribute = node
        .named_children(&mut node.walk())
        .find(|child| child.node_name() == node!(rust "attribute"))?;
    let condition = CONDITIONS.contains(&text(attribute.named_child(0)?, source));
    let arguments = attribute.field(field!(rust "arguments"))?;
    (condition && names_clippy(arguments, source)).then_some(CLIPPY)
}
fn arguments(name: Node<'_>) -> Option<Node<'_>> {
    let next = name.next_sibling()?;
    let invoked = next.node_name() == node!(rust "!");
    let tree = if invoked { next.next_sibling()? } else { next };
    let delimited = tree.node_name() == node!(rust "token_tree");
    delimited.then_some(tree)
}
fn names_clippy(node: Node<'_>, source: Code<'_>) -> bool {
    let named = node.node_name() == node!(rust "identifier") && text(node, source) == CLIPPY;
    let path = node
        .next_sibling()
        .is_some_and(|next| text(next, source) == "::");
    let condition = named && !path;
    let mut cursor = node.walk();
    condition
        || node
            .children(&mut cursor)
            .any(|child| names_clippy(child, source))
}
pub(super) fn clippy_allowed(node: Node<'_>, source: Code<'_>, symbol: &str) -> bool {
    let Some(lint) = clippy_lint(symbol) else {
        return false;
    };
    std::iter::successors(node.parent(), Node::parent).any(|item| {
        attributed(item, source, |attribute, source| {
            allows(attribute, source, lint)
        })
    })
}
fn clippy_lint(symbol: &str) -> Option<&'static str> {
    match symbol {
        "unwrap" | "unwrap_err" => Some("clippy::unwrap_used"),
        "expect" | "expect_err" => Some("clippy::expect_used"),
        "panic" => Some("clippy::panic"),
        "todo" => Some("clippy::todo"),
        "unimplemented" => Some("clippy::unimplemented"),
        "unreachable" => Some("clippy::unreachable"),
        _ => None,
    }
}
fn allows(item: Node<'_>, source: Code<'_>, lint: &str) -> bool {
    let Some(attribute) = item
        .named_children(&mut item.walk())
        .find(|child| child.node_name() == node!(rust "attribute"))
    else {
        return false;
    };
    let suppressing = attribute
        .named_child(0)
        .is_some_and(|name| matches!(text(name, source), "allow" | "expect"));
    let lints = attribute
        .field(field!(rust "arguments"))
        .map_or("", |arguments| text(arguments, source));
    let listed = lints
        .trim_start_matches('(')
        .trim_end_matches(')')
        .split(',')
        .any(|name| name.trim() == lint);
    suppressing && listed
}
fn suppression<'a>(node: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let attribute = node
        .named_children(&mut node.walk())
        .find(|child| child.node_name() == node!(rust "attribute"))?;
    let name = text(attribute.named_child(0)?, source);
    let conditional = name == "cfg_attr";
    if conditional {
        return conditional_head(attribute.field(field!(rust "arguments"))?, source);
    }
    SUPPRESSIONS.contains(&name).then_some(name)
}
fn conditional_head<'a>(arguments: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let mut cursor = arguments.walk();
    let mut argument = false;
    for token in arguments.children(&mut cursor) {
        let separator = token.node_name() == node!(rust ",");
        if separator {
            argument = true;
            continue;
        }
        let name = text(token, source);
        let head = argument
            && token.node_name() == node!(rust "identifier")
            && SUPPRESSIONS.contains(&name);
        if head {
            return Some(name);
        }
        argument = false;
    }
    None
}
