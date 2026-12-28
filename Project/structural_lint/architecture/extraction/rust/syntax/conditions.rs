use super::path_syntax::{Attribute, compact};
use crate::structural_lint::architecture::extraction::references::Source;
use grammar_names::{Syntax, field, node};
use std::iter::successors;
use tree_sitter::Node;

fn decorates(node: &Node<'_>) -> bool {
    node.is_extra() || node.node_name() == node!(rust "attribute_item")
}

pub fn decorations(item: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    successors(item.prev_named_sibling(), Node::prev_named_sibling).take_while(decorates)
}

pub fn conditions(source: &Source<'_>, item: Node<'_>) -> Vec<String> {
    let written = decorations(item).chain(opening_attributes(item));
    written.flat_map(|node| required(source, node)).collect()
}

pub fn conditions_in_a_list(source: &Source<'_>, list: &[Node<'_>], index: usize) -> Vec<String> {
    let above = list.iter().take(index).rev().copied().take_while(decorates);
    let within = list.get(index).copied().into_iter();
    let written = above.chain(within.flat_map(opening_attributes));
    written.flat_map(|node| required(source, node)).collect()
}

fn opening_attributes(item: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let body = item.field(field!(rust "body")).into_iter();
    let within = body.flat_map(|body| Vec::from_iter(body.named_children(&mut body.walk())));
    within.filter(|node| node.node_name() == node!(rust "inner_attribute_item"))
}

pub fn in_every_build(written: &[Vec<String>]) -> bool {
    let mut each = written.iter();
    each.any(|conditions| match conditions.as_slice() {
        [] => true,
        [only] => written.contains(&vec![format!("(not{only})")]),
        [_, ..] => false,
    })
}

pub fn any_of(written: &[Vec<String>]) -> Vec<String> {
    match in_every_build(written) {
        true => Vec::new(),
        false => written.concat(),
    }
}

fn required(source: &Source<'_>, attribute: Node<'_>) -> Vec<String> {
    let written = Attribute::written(source, attribute).into_iter();
    let applied = written.flat_map(|attribute| attribute.applied(source));
    let conditions = applied.filter(|attribute| attribute.path == "cfg");
    let arguments = conditions.filter_map(|condition| condition.arguments);
    arguments
        .map(|arguments| predicate_text(source, arguments))
        .collect()
}

fn predicate_text(source: &Source<'_>, arguments: Node<'_>) -> String {
    let mut text = String::new();
    let mut pending = vec![arguments];
    while let Some(node) = pending.pop() {
        let children = node.children(&mut node.walk()).collect::<Vec<_>>();
        match children.is_empty() {
            _ if node.is_extra() => {}
            true => text.push_str(source.text(node)),
            false => pending.extend(children.into_iter().rev()),
        }
    }
    compact(&text).replace(",)", ")")
}

pub fn of_the_file(source: &mut Source<'_>, attribute: Node<'_>) {
    let inner = attribute.node_name() == node!(rust "inner_attribute_item");
    let owner = attribute.parent().map(|owner| owner.node_name());
    let whole = inner && owner == Some(node!(rust "source_file"));
    if whole {
        let written = required(source, attribute);
        source.output.rust_conditions.extend(written);
    }
}

pub fn analyzed(source: &Source<'_>, condition: &Attribute<'_>) -> bool {
    let arguments = condition.arguments;
    arguments.is_some_and(|arguments| supported(&predicate_text(source, arguments)))
}

pub(super) fn supported(arguments: &str) -> bool {
    arguments
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
        .is_some_and(predicate)
}
fn predicate(text: &str) -> bool {
    if let Some((operator, rest)) = text.split_once('(') {
        let arguments = rest.strip_suffix(')').and_then(split);
        return match (operator, arguments) {
            ("not", Some(arguments)) => {
                arguments.len() == 1 && arguments.iter().all(|a| predicate(a))
            }
            ("any" | "all", Some(arguments)) => arguments.iter().all(|a| predicate(a)),
            _ => false,
        };
    }
    if let Some((key, value)) = text.split_once('=') {
        return match key {
            "target_os" | "target_family" => literal(value, platform_character),
            "feature" => literal(value, feature_character),
            _ => false,
        };
    }
    matches!(text, "test" | "unix" | "windows")
}
fn platform_character(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'
}
fn feature_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '.')
}
fn literal(value: &str, allowed: fn(char) -> bool) -> bool {
    value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .is_some_and(|name| !name.is_empty() && name.chars().all(allowed))
}
fn split(text: &str) -> Option<Vec<&str>> {
    let mut depth = 0usize;
    let mut start = 0;
    let mut parts = Vec::new();
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                parts.push(text.get(start..index)?);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(text.get(start..)?);
    let balanced = depth == 0;
    balanced.then_some(parts)
}
