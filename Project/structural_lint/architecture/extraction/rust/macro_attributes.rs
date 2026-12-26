use super::standard_attributes::{standard, tools_in_brackets};
use crate::structural_lint::architecture::extraction::references::Source;
use grammar_names::{Syntax, node};
use tree_sitter::Node;

// DECISION: D136
pub(super) fn standard_name(source: &Source<'_>, start: Node<'_>, path: &str) -> bool {
    let attribute = standard(path) && names_attribute(source, start);
    let argument = group(start).and_then(before).is_some_and(|owner| {
        let mut tools = tools_in_brackets(name(source, owner)).iter();
        tools.any(|tool| path.starts_with(tool)) && names_attribute(source, owner)
    });
    attribute || argument
}

fn names_attribute(source: &Source<'_>, start: Node<'_>) -> bool {
    let first = before(start).is_some_and(|sign| {
        matches!(
            sign.node_name(),
            node!(rust "[") | node!(rust "(") | node!(rust ",")
        )
    });
    first && group(start).is_some_and(|group| marked(group) || applies(source, group))
}

fn applies(source: &Source<'_>, group: Node<'_>) -> bool {
    before(group).is_some_and(|owner| {
        let applying = matches!(name(source, owner), "cfg_attr" | "unsafe");
        applying && names_attribute(source, owner)
    })
}

fn name<'s>(source: &'s Source<'_>, token: Node<'_>) -> &'s str {
    source.text(token).trim_prefix("r#")
}

fn marked(group: Node<'_>) -> bool {
    let bracketed = group
        .child(0)
        .is_some_and(|open| open.node_name() == node!(rust "["));
    let sign = before(group).and_then(|sign| match sign.node_name() {
        node!(rust "!") => before(sign),
        _ => Some(sign),
    });
    bracketed && sign.is_some_and(hash)
}

fn group(token: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(token.parent(), Node::parent).find(|group| !repeats(*group))
}

fn repeats(group: Node<'_>) -> bool {
    let parenthesized = group
        .child(0)
        .is_some_and(|open| open.node_name() == node!(rust "("));
    let quoted = parenthesized && before(group).is_some_and(hash);
    quoted || group.node_name() == node!(rust "token_repetition")
}

fn before(token: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(token.prev_sibling(), Node::prev_sibling).find(|token| !token.is_extra())
}

fn hash(sign: Node<'_>) -> bool {
    sign.node_name() == node!(rust "#")
}
