use super::path_syntax::compact;
use super::prelude::standard_macro;
use super::standard_attributes::{standard, tools_in_brackets};
use crate::structural_lint::architecture::extraction::references::Source;
use grammar_names::{Syntax, field, node};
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
    let first = before(start).is_some_and(opens_a_name);
    first && group(start).is_some_and(|group| marked(group) || applies(source, group))
}

fn opens_a_name(sign: Node<'_>) -> bool {
    let repetition = match sign.node_name() {
        node!(rust "[") | node!(rust "(") | node!(rust ",") => return true,
        node!(rust "*") => before(sign),
        _ => Some(sign),
    };
    repetition.is_some_and(|group| repeats(group) && ends_with_comma(group))
}

fn ends_with_comma(repetition: Node<'_>) -> bool {
    repetition
        .children(&mut repetition.walk())
        .find(|token| token.node_name() == node!(rust ")"))
        .and_then(before)
        .is_some_and(|last| last.node_name() == node!(rust ","))
}

fn applies(source: &Source<'_>, group: Node<'_>) -> bool {
    before(group)
        .is_some_and(|owner| name(source, owner) == "cfg_attr" && names_attribute(source, owner))
}

fn name<'s>(source: &'s Source<'_>, token: Node<'_>) -> &'s str {
    source.text(token).trim_prefix("r#")
}

pub(super) fn marked(group: Node<'_>) -> bool {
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

pub(super) fn text(call: Node<'_>) -> Option<Node<'_>> {
    call.named_children(&mut call.walk())
        .find(|child| child.node_name() == node!(rust "token_tree"))
}

// DECISION: D105
pub(super) fn defining_call<'t>(source: &Source<'_>, node: Node<'t>) -> Option<Node<'t>> {
    let name = node.field(field!(rust "macro"))?;
    let foreign = !standard_macro(&compact(source.text(name)));
    foreign.then(|| text(node)).flatten()
}

struct Stands<'t> {
    before: Node<'t>,
    name: Node<'t>,
    after: Node<'t>,
}

impl Stands<'_> {
    fn as_an_item(&self) -> bool {
        matches!(
            self.before.node_name(),
            node!(rust "fn")
                | node!(rust "struct")
                | node!(rust "enum")
                | node!(rust "union")
                | node!(rust "trait")
                | node!(rust "type")
                | node!(rust "const")
                | node!(rust "static")
        )
    }

    fn as_an_argument(&self) -> bool {
        let opened = self.after.child(0).map(|bracket| bracket.node_name());
        let entered = matches!(
            self.after.node_name(),
            node!(rust "::") | node!(rust ".") | node!(rust "!")
        );
        let used = entered || opened == Some(node!(rust "("));
        let first = matches!(
            self.before.node_name(),
            node!(rust "(")
                | node!(rust "[")
                | node!(rust "{")
                | node!(rust ",")
                | node!(rust ";")
                | node!(rust "let")
                | node!(rust "mutable_specifier")
                | node!(rust "identifier")
        );
        first && !used
    }
}

fn words(text: Node<'_>) -> Vec<Stands<'_>> {
    let mut words = Vec::new();
    let mut pending = vec![text];
    while let Some(group) = pending.pop() {
        let children = Vec::from_iter(group.children(&mut group.walk()));
        let tokens = children.into_iter().filter(|token| !token.is_extra());
        let tokens = Vec::from_iter(tokens);
        let stands = tokens.array_windows().map(|[before, name, after]| Stands {
            before: *before,
            name: *name,
            after: *after,
        });
        words.extend(stands.filter(|word| word.name.node_name() == node!(rust "identifier")));
        pending.extend(tokens.into_iter().filter(|token| token.child_count() > 0));
    }
    words
}

// DECISION: D105
pub(super) fn introduced(source: &Source<'_>, text: Node<'_>) -> Vec<String> {
    let words = words(text).into_iter();
    let words = words.filter(|word| word.as_an_item() || word.as_an_argument());
    words.map(|word| compact(source.text(word.name))).collect()
}

// DECISION: D105
pub(super) fn item_names(source: &Source<'_>, text: Node<'_>) -> Vec<String> {
    let words = words(text).into_iter();
    let words = words.filter(Stands::as_an_item);
    words.map(|word| compact(source.text(word.name))).collect()
}

pub(super) fn statement(node: Node<'_>) -> Node<'_> {
    let statement = node
        .parent()
        .filter(|parent| parent.node_name() == node!(rust "expression_statement"));
    statement.unwrap_or(node)
}
