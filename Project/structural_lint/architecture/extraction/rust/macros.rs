use super::conditions::conditions;
use super::macro_attributes::standard_name;
use super::path_syntax::{
    Import, compact, imports, module_item, opens_generics, scope, self_path, string_literal,
};
use super::prelude::standard_macro;
use super::recording;
use crate::structural_lint::architecture::extraction::references::{
    Access, Namespace, PathEnd, RustItem, RustMacro, Source, Target, WrittenIn,
};
use grammar_names::{Syntax, field, node};
use std::ops::Range;
use tree_sitter::Node;

pub(super) fn inspect(source: &mut Source<'_>, node: Node<'_>) {
    if let Some(name) = node.field(field!(rust "macro")) {
        let path = compact(source.text(name));
        let source_inclusion =
            matches!(path.as_str(), "include" | "std::include" | "core::include");
        if source_inclusion {
            include(source, node);
            return;
        }
        let defines_items = item_position(node);
        if defines_items {
            source.output.rust_generated.push(scope(source, node));
        }
        let local_import = !path.contains("::") && lexical_import(source, node, &path);
        if local_import {
            source.unsupported(node, "block-local macro imports require lexical resolution");
            return;
        }
        recording::record(
            source,
            name,
            Target::RustMacro(RustMacro {
                path,
                scope: scope(source, node),
                literal: node
                    .named_children(&mut node.walk())
                    .find(|child| child.node_name() == node!(rust "token_tree"))
                    .and_then(|tokens| literal(source, tokens)),
            }),
        );
    }
    for child in node.named_children(&mut node.walk()) {
        let tokens = child.node_name() == node!(rust "token_tree");
        if tokens {
            inspect_tokens(source, child);
        }
    }
}

// DECISION: D136
fn item_position(node: Node<'_>) -> bool {
    module_item(statement(node))
}

fn statement(node: Node<'_>) -> Node<'_> {
    let statement = node
        .parent()
        .filter(|parent| parent.node_name() == node!(rust "expression_statement"));
    statement.unwrap_or(node)
}

// DECISION: D136
fn include(source: &mut Source<'_>, node: Node<'_>) {
    let tokens = node
        .named_children(&mut node.walk())
        .find(|child| child.node_name() == node!(rust "token_tree"));
    let scope = scope(source, node);
    if let Some(file) = tokens.and_then(|tokens| literal(source, tokens)) {
        let conditions = conditions(source, statement(node));
        let included = Target::RustInclude {
            file,
            scope,
            conditions,
        };
        source.record(node, included);
        return;
    }
    let generated = tokens.is_some_and(|tokens| build_output(source.text(tokens)));
    if generated {
        source.output.rust_generated.push(scope);
    } else {
        source.unsupported(
            node,
            "Rust source include needs a literal path or OUT_DIR build output",
        );
    }
}

fn build_output(tokens: &str) -> bool {
    let compact: String = tokens.split_whitespace().collect();
    compact
        .strip_prefix("(concat!(env!(\"OUT_DIR\"),\"")
        .and_then(|rest| rest.strip_suffix("\"))"))
        .is_some_and(|name| !name.contains('"'))
}

// DECISION: D136
pub(super) fn definition(source: &mut Source<'_>, node: Node<'_>) {
    if let Some(name) = node.field(field!(rust "name")) {
        let item = RustItem {
            name: compact(source.text(name)),
            scope: scope(source, node),
            access: Access::Private,
            conditions: Vec::new(),
            offered: None,
            namespace: Namespace::Values,
        };
        source.output.rust_macros.push(item);
    }
    for rule in node.named_children(&mut node.walk()) {
        if let Some(body) = rule.field(field!(rust "right")) {
            inspect_tokens(source, body);
        }
    }
}

fn lexical_import(source: &Source<'_>, node: Node<'_>, name: &str) -> bool {
    let mut parent = node.parent();
    while let Some(block) = parent {
        let lexical = block.node_name() == node!(rust "block");
        if lexical {
            let mut cursor = block.walk();
            let children = block.named_children(&mut cursor);
            let mut imports = children.flat_map(|child| imports(source, child));
            let foreign = imports.any(|import| foreign_macro(&import, name));
            if foreign {
                return true;
            }
        }
        parent = block.parent();
    }
    false
}

fn foreign_macro(import: &Import, name: &str) -> bool {
    let standard = standard_macro(name);
    let path = import.path.trim_start_matches("::").split_once("::");
    let itself = match path {
        Some(("std" | "core" | "alloc", rest)) => standard && rest == name,
        Some(_) | None => false,
    };
    match import.name.as_str() {
        "*" => !standard,
        imported => imported == name && !itself,
    }
}

fn identifier(node: Node<'_>) -> bool {
    matches!(
        node.node_name(),
        node!(rust "identifier") | node!(rust "crate") | node!(rust "self") | node!(rust "super")
    )
}

// DECISION: D136
fn path_start(source: &Source<'_>, node: Node<'_>) -> bool {
    let crate_variable =
        node.node_name() == node!(rust "metavariable") && source.text(node) == "$crate";
    identifier(node) || crate_variable
}

struct Tokens<'t> {
    nodes: Vec<Node<'t>>,
    first_less: Option<usize>,
}

impl<'t> Tokens<'t> {
    fn of(tree: Node<'t>) -> Self {
        let mut cursor = tree.walk();
        let nodes = tree.children(&mut cursor).filter(|node| !node.is_extra());
        let nodes = Vec::from_iter(nodes);
        let less = |node: &Node<'_>| node.node_name() == node!(rust "<");
        let first_less = nodes.iter().position(less);
        Self { nodes, first_less }
    }
}

fn inspect_tokens(source: &mut Source<'_>, tree: Node<'_>) {
    let tokens = Tokens::of(tree);
    let mut index = 0;
    while let Some(node) = tokens.nodes.get(index).copied() {
        super::calls::token(source, &tokens.nodes, index);
        let declaration = matches!(node.node_name(), node!(rust "use") | node!(rust "mod"));
        if declaration {
            source.unsupported(
                node,
                "declarations inside macro arguments require expansion and lexical analysis",
            );
        }
        let nested = matches!(
            node.node_name(),
            node!(rust "token_tree") | node!(rust "token_repetition")
        );
        if nested {
            inspect_tokens(source, node);
        }
        let starts_path = path_start(source, node);
        if starts_path {
            let path = token_path(source, &tokens, index);
            let next = path.next;
            let following = tokens.nodes.get(next + 1).copied();
            let macro_call = tokens
                .nodes
                .get(next)
                .is_some_and(|node| node.node_name() == node!(rust "!"));
            let arguments = macro_call.then(|| following.unwrap_or(node));
            record(source, node, path, arguments);
            index = next;
        } else {
            index += 1;
        }
    }
}

struct TokenPath {
    path: String,
    end: PathEnd,
    next: usize,
}

fn token_path(source: &Source<'_>, tokens: &Tokens<'_>, start: usize) -> TokenPath {
    let nodes = &tokens.nodes;
    let mut path = compact(source.text(nodes[start])).replace("$crate", "crate");
    let from_the_root = rooted(&nodes[..start]);
    if from_the_root {
        path.insert_str(0, "::");
    }
    let mut index = start + 1;
    while let Some(pair) = nodes.get(index..index + 2) {
        let continuation = pair[0].node_name() == node!(rust "::") && identifier(pair[1]);
        let finished = !continuation;
        if finished {
            break;
        }
        path.push_str("::");
        path.push_str(&compact(source.text(pair[1])));
        index += 2;
    }
    let end = path_end(source, tokens, start..index);
    let next = index;
    TokenPath { path, end, next }
}

fn path_end(source: &Source<'_>, tokens: &Tokens<'_>, path: Range<usize>) -> PathEnd {
    let Tokens { nodes, first_less } = tokens;
    let (before, after) = (&nodes[..path.start], &nodes[path.end..]);
    let sign = |node: Option<&Node<'_>>| node.map_or("", |node| source.text(*node));
    let next = after.first().copied();
    let called = next
        .and_then(|next| next.child(0))
        .map(|bracket| bracket.node_name());
    let opened = first_less.is_some_and(|less| less < path.start);
    match (sign(before.last()), sign(after.first())) {
        (_, "::") => after_colons(after),
        _ if called == Some(node!(rust "(")) => PathEnd::Name,
        (_, ">" | ">>") if opened => PathEnd::Type,
        ("as" | "->" | "dyn" | "impl", _)
        | (_, "<" | "for")
        | ("<", "," | "as")
        | (":", "=" | ";")
        | ("&", "|") => PathEnd::Type,
        _ if next.is_some_and(continues_a_type) => PathEnd::Type,
        _ => PathEnd::Name,
    }
}

fn after_colons(after: &[Node<'_>]) -> PathEnd {
    let [_, following @ ..] = after else {
        return PathEnd::Name;
    };
    match following.first().copied().map(opens_generics) {
        None => PathEnd::Name,
        Some(false) => PathEnd::Module,
        Some(true) if past_generics(following).is_some_and(continues_a_type) => PathEnd::Type,
        Some(true) => PathEnd::Name,
    }
}

fn past_generics<'t>(tokens: &[Node<'t>]) -> Option<Node<'t>> {
    let mut depth = 0;
    let closing = tokens.iter().position(|token| {
        depth += match token.node_name() {
            node!(rust "<") => 1,
            node!(rust "<<") => 2,
            node!(rust ">") => -1,
            node!(rust ">>") => -2,
            _ => 0,
        };
        depth <= 0
    })?;
    tokens.get(closing + 1).copied()
}

fn continues_a_type(token: Node<'_>) -> bool {
    let braces = token.child(0).map(|bracket| bracket.node_name()) == Some(node!(rust "{"));
    braces || token.node_name() == node!(rust "::")
}

fn rooted(before: &[Node<'_>]) -> bool {
    let [earlier @ .., colons] = before else {
        return false;
    };
    let continued = earlier.last().is_some_and(|owner| match owner.node_name() {
        node!(rust ">") | node!(rust ">>") => owner.end_byte() == colons.start_byte(),
        node!(rust "metavariable")
        | node!(rust "primitive_type")
        | node!(rust "token_repetition")
        | node!(rust "default")
        | node!(rust "union")
        | node!(rust "gen") => true,
        _ => false,
    });
    colons.node_name() == node!(rust "::") && !continued
}

fn record(source: &mut Source<'_>, node: Node<'_>, path: TokenPath, arguments: Option<Node<'_>>) {
    let TokenPath { path, end, .. } = path;
    let scope = scope(source, node);
    if let Some(arguments) = arguments {
        recording::record(
            source,
            node,
            Target::RustMacro(RustMacro {
                path,
                scope,
                literal: literal(source, arguments),
            }),
        );
    } else {
        let path = self_path(source, node, path);
        // DECISION: D136
        let qualified = path.trim_prefix("::").contains("::") && !path.starts_with("Self::");
        let resolvable = qualified && !standard_name(source, node, &path);
        if resolvable {
            let written_in = written_in(node);
            let target = Target::RustPath {
                path,
                end,
                scope,
                wildcards: Vec::new(),
                written_in,
            };
            recording::record(source, node, target);
        }
    }
}

fn written_in(node: Node<'_>) -> WrittenIn {
    let mut owners = std::iter::successors(node.parent(), Node::parent);
    let rule = owners.any(|owner| owner.node_name() == node!(rust "macro_definition"));
    match rule {
        true => WrittenIn::MacroRule,
        false => WrittenIn::Module,
    }
}

fn literal(source: &Source<'_>, tokens: Node<'_>) -> Option<String> {
    let children: Vec<_> = tokens
        .named_children(&mut tokens.walk())
        .filter(|child| !child.is_extra())
        .collect();
    let [value] = children.as_slice() else {
        return None;
    };
    string_literal(source, *value)
}
