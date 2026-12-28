use super::path_syntax::compact;
use super::prelude::standard_macro;
use super::standard_attributes::{standard, tools_in_brackets};
use crate::structural_lint::architecture::extraction::references::Source;
use grammar_names::{Syntax, field, node};
use std::iter::successors;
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
    successors(token.parent(), Node::parent).find(|group| !repeats(*group))
}

fn repeats(group: Node<'_>) -> bool {
    let parenthesized = group
        .child(0)
        .is_some_and(|open| open.node_name() == node!(rust "("));
    let quoted = parenthesized && before(group).is_some_and(hash);
    quoted || group.node_name() == node!(rust "token_repetition")
}

fn before(token: Node<'_>) -> Option<Node<'_>> {
    successors(token.prev_sibling(), Node::prev_sibling).find(|token| !token.is_extra())
}

fn hash(sign: Node<'_>) -> bool {
    sign.node_name() == node!(rust "#")
}

pub(super) fn text(call: Node<'_>) -> Option<Node<'_>> {
    call.named_children(&mut call.walk())
        .find(|child| child.node_name() == node!(rust "token_tree"))
}

// DECISION: D105
pub(super) struct Leaves {
    pub(super) macros: Vec<String>,
    pub(super) names: Vec<String>,
}

// DECISION: D105
pub(super) fn leaves(source: &Source<'_>, call: Node<'_>) -> Option<Leaves> {
    let name = compact(source.text(call.field(field!(rust "macro"))?));
    let text = text(call)?;
    match name.as_str() {
        "thread_local" => Some(Leaves {
            macros: Vec::new(),
            names: item_names(source, text),
        }),
        _ if standard_macro(&name) => None,
        _ => Some(Leaves {
            macros: name
                .rsplit("::")
                .next()
                .map(str::to_owned)
                .into_iter()
                .collect(),
            names: introduced(source, text),
        }),
    }
}

enum Body {
    Code,
    Variants,
}

fn body(group: Node<'_>) -> Option<Body> {
    let mut earlier = successors(before(group), |sign| before(*sign))
        .take_while(|sign| !braced(*sign) && sign.node_name() != node!(rust ";"));
    let told = earlier.find_map(|sign| match sign.node_name() {
        node!(rust "fn") | node!(rust "=") | node!(rust "=>") => Some(Body::Code),
        node!(rust "enum") => Some(Body::Variants),
        _ => None,
    });
    let within = group.parent().is_some_and(|holder| grouped(&holder));
    let named = before(group).is_some_and(|sign| sign.node_name() == node!(rust "identifier"));
    let block = braced(group) && within && !named;
    told.or(block.then_some(Body::Code))
}

fn grouped(owner: &Node<'_>) -> bool {
    matches!(
        owner.node_name(),
        node!(rust "token_tree") | node!(rust "token_repetition")
    )
}

fn braced(token: Node<'_>) -> bool {
    token.child(0).map(|bracket| bracket.node_name()) == Some(node!(rust "{"))
}

// DECISION: D105
pub(super) fn may_declare(source: &Source<'_>, word: Node<'_>) -> bool {
    let mut groups = successors(word.parent(), Node::parent).take_while(grouped);
    match groups.find_map(body) {
        Some(Body::Code) => return false,
        Some(Body::Variants) => return true,
        None => {}
    }
    let mut owners = successors(word.parent(), Node::parent);
    let call = owners.find(|owner| !grouped(owner));
    let among_items = call.is_some_and(|call| defines_items(source, call));
    among_items && starts_an_entry(word)
}

fn defines_items(source: &Source<'_>, call: Node<'_>) -> bool {
    let name = call.field(field!(rust "macro"));
    let foreign = name.is_some_and(|name| !standard_macro(&compact(source.text(name))));
    let holder = statement(call).parent().map(|holder| holder.node_name());
    let listed = matches!(
        holder,
        Some(node!(rust "source_file") | node!(rust "declaration_list"))
    );
    foreign && listed
}

fn starts_an_entry(word: Node<'_>) -> bool {
    let first = before(word).is_some_and(|sign| {
        matches!(
            sign.node_name(),
            node!(rust "(")
                | node!(rust "[")
                | node!(rust "{")
                | node!(rust ",")
                | node!(rust ";")
                | node!(rust "pub")
                | node!(rust "token_tree")
        )
    });
    let given = word.next_sibling();
    let filled = given.is_some_and(|given| {
        let within = Vec::from_iter(given.named_children(&mut given.walk()));
        !within.is_empty() && !within.into_iter().any(literal)
    });
    let asked = given.and_then(|given| given.next_sibling());
    let asked =
        asked.is_some_and(|sign| matches!(sign.node_name(), node!(rust ".") | node!(rust "?")));
    first && filled && !asked
}

fn literal(token: Node<'_>) -> bool {
    matches!(
        token.node_name(),
        node!(rust "string_literal")
            | node!(rust "raw_string_literal")
            | node!(rust "char_literal")
            | node!(rust "boolean_literal")
            | node!(rust "integer_literal")
            | node!(rust "float_literal")
    )
}

struct Stands<'t> {
    before: Node<'t>,
    name: Node<'t>,
    after: Node<'t>,
}

fn names_an_item(keyword: Node<'_>) -> bool {
    matches!(
        keyword.node_name(),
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

impl Stands<'_> {
    fn as_an_item(&self) -> bool {
        names_an_item(self.before)
    }

    fn variants(&self) -> Vec<Node<'_>> {
        let sum = self.before.node_name() == node!(rust "enum");
        let mut later = successors(self.name.next_sibling(), Node::next_sibling)
            .take_while(|token| sum && token.node_name() != node!(rust ";"));
        let body = later.find(|token| braced(*token));
        let body = body.map(|body| Vec::from_iter(body.children(&mut body.walk())));
        let tokens = body.into_iter().flatten().filter(|token| !token.is_extra());
        let tokens = Vec::from_iter(tokens);
        let pairs = tokens.array_windows().filter(|[before, name]| {
            let first = matches!(
                before.node_name(),
                node!(rust "{") | node!(rust ",") | node!(rust "token_tree")
            );
            first && name.node_name() == node!(rust "identifier")
        });
        pairs.map(|[_, name]| *name).collect()
    }

    fn as_a_call(&self) -> bool {
        self.after.node_name() == node!(rust "!")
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
        pending.extend(beside_items(tokens));
    }
    words
}

// DECISION: D105
fn beside_items(mut tokens: Vec<Node<'_>>) -> Vec<Node<'_>> {
    let mut item = false;
    tokens.retain(|token| {
        let braces = braced(*token);
        let body = item && braces;
        let nameless = token.node_name() == node!(rust "impl");
        let ended = braces || token.node_name() == node!(rust ";");
        item |= nameless || names_an_item(*token);
        item &= !ended;
        token.child_count() > 0 && !body
    });
    tokens
}

// DECISION: D105
pub(super) fn introduced(source: &Source<'_>, text: Node<'_>) -> Vec<String> {
    let words = words(text).into_iter();
    let given = words.filter(|word| word.as_an_argument() || may_declare(source, word.name));
    let mut names = item_names(source, text);
    names.extend(given.map(|word| compact(source.text(word.name))));
    names
}

// DECISION: D105
pub(super) fn item_names(source: &Source<'_>, text: Node<'_>) -> Vec<String> {
    let words = words(text).into_iter();
    let mut names = Vec::new();
    for item in words.filter(Stands::as_an_item) {
        let name = compact(source.text(item.name));
        let variants = item.variants().into_iter();
        let variants = variants.map(|variant| compact(source.text(variant)));
        names.extend(variants.map(|variant| format!("{name}::{variant}")));
        names.push(name);
    }
    names
}

// DECISION: D105
pub(super) fn called(source: &Source<'_>, text: Node<'_>) -> Vec<String> {
    let words = words(text).into_iter();
    let words = words.filter(Stands::as_a_call);
    words.map(|word| compact(source.text(word.name))).collect()
}

pub(super) fn statement(node: Node<'_>) -> Node<'_> {
    let statement = node
        .parent()
        .filter(|parent| parent.node_name() == node!(rust "expression_statement"));
    statement.unwrap_or(node)
}
