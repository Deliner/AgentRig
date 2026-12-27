use super::macro_attributes::marked;
use super::path_syntax::{compact, name_scopes, opens_generics};
use super::prelude::gives_function;
use crate::structural_lint::architecture::extraction::references::{
    CalledName, PropagatedCall, Source,
};
use grammar_names::{Syntax, field, node};
use std::{
    collections::{BTreeSet, HashMap},
    iter::successors,
    ops::Range,
};
use tree_sitter::Node;

pub fn called(source: &Source<'_>, root: Node<'_>) -> BTreeSet<CalledName> {
    let mut called = Vec::new();
    let mut locals = HashMap::<String, Vec<Range<usize>>>::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let attribute = attribute(node);
        if attribute {
            continue;
        }
        let children: Vec<_> = node.children(&mut node.walk()).collect();
        let names = match node.node_name() {
            node!(rust "call_expression") | node!(rust "generic_function") => {
                node.field(field!(rust "function")).into_iter().collect()
            }
            node!(rust "arguments") => children.clone(),
            node!(rust "token_tree") | node!(rust "token_repetition") => called_tokens(&children),
            _ => Vec::new(),
        };
        called.extend(names.into_iter().filter(|name| identifier(*name)));
        for local in bound(node, &children) {
            let name = compact(source.text(local));
            locals.entry(name).or_default().extend(seen(local));
        }
        pending.extend(children);
    }
    let outer = called.into_iter().filter_map(|node| {
        let name = compact(source.text(node));
        let mut places = locals.get(&name).into_iter().flatten();
        let local = places.any(|place| place.contains(&node.start_byte()));
        let scope = (!local)
            .then(|| giving_scope(source, node, &name))
            .flatten()?;
        Some(CalledName { name, scope })
    });
    outer.collect()
}

fn giving_scope(source: &Source<'_>, called: Node<'_>, name: &str) -> Option<usize> {
    let scopes = Vec::from_iter(name_scopes(called));
    let (file, inner) = scopes.split_last()?;
    let gives = |scope: &&Node<'_>| {
        let mut items = Vec::from_iter(scope.named_children(&mut scope.walk())).into_iter();
        items.any(|item| gives_function(source, item, name))
    };
    Some(inner.iter().find(gives).unwrap_or(file).id())
}

fn attribute(node: Node<'_>) -> bool {
    match node.node_name() {
        node!(rust "attribute_item") | node!(rust "inner_attribute_item") => true,
        node!(rust "token_tree") => marked(node),
        _ => false,
    }
}

fn bound<'t>(node: Node<'t>, children: &[Node<'t>]) -> Vec<Node<'t>> {
    let mut pending: Vec<_> = match node.node_name() {
        node!(rust "let_declaration")
        | node!(rust "let_condition")
        | node!(rust "parameter")
        | node!(rust "for_expression") => node.field(field!(rust "pattern")).into_iter().collect(),
        node!(rust "match_pattern") => children.first().copied().into_iter().collect(),
        node!(rust "closure_parameters") => children.to_vec(),
        _ => Vec::new(),
    };
    let mut names = match node.node_name() {
        node!(rust "token_tree") | node!(rust "token_repetition") => bound_tokens(children),
        _ => Vec::new(),
    };
    while let Some(pattern) = pending.pop() {
        let name = matches!(
            pattern.node_name(),
            node!(rust "identifier") | node!(rust "shorthand_field_identifier")
        );
        if name {
            names.push(pattern);
        }
        match pattern.node_name() {
            node!(rust "scoped_identifier") | node!(rust "scoped_type_identifier") => {}
            _ => pending.extend(pattern.children(&mut pattern.walk())),
        }
    }
    names
}

fn bound_tokens<'t>(tokens: &[Node<'t>]) -> Vec<Node<'t>> {
    let tokens = written(tokens);
    let bound = tokens.array_windows().filter(|[before, name, after]| {
        let binds = match (before.node_name(), after.node_name()) {
            (node!(rust ".") | node!(rust "::"), _) | (_, node!(rust "::")) => false,
            (node!(rust "let") | node!(rust "for"), _) | (_, node!(rust "|")) => true,
            (before, node!(rust ",") | node!(rust ":")) => before == node!(rust "|"),
            _ => false,
        };
        binds && identifier(*name)
    });
    bound.map(|[_, name, _]| *name).collect()
}

fn written<'t>(tokens: &[Node<'t>]) -> Vec<Node<'t>> {
    let tokens = tokens.iter().filter(|token| !token.is_extra());
    tokens.copied().collect()
}

fn seen(local: Node<'_>) -> Option<Range<usize>> {
    let mut start = local.end_byte();
    for owner in successors(local.parent(), Node::parent) {
        match owner.node_name() {
            node!(rust "let_declaration") | node!(rust "let_condition") => {
                start = owner.end_byte();
            }
            node!(rust "for_expression") => {
                let taken = owner.field(field!(rust "value"))?;
                return Some(taken.end_byte()..owner.end_byte());
            }
            node!(rust "block")
            | node!(rust "token_tree")
            | node!(rust "token_repetition")
            | node!(rust "function_item")
            | node!(rust "closure_expression")
            | node!(rust "match_arm")
            | node!(rust "while_expression") => return Some(start..owner.end_byte()),
            node!(rust "if_expression") => {
                let taken = owner.field(field!(rust "consequence"))?;
                return Some(start..taken.end_byte());
            }
            _ => {}
        }
    }
    None
}

fn called_tokens<'t>(tokens: &[Node<'t>]) -> Vec<Node<'t>> {
    let tokens = written(tokens);
    let used = tokens.array_windows().filter(|[before, name, after]| {
        let opened = after.child(0).map(|bracket| bracket.node_name());
        let generic = after.node_name() == node!(rust "::")
            && after.next_sibling().is_some_and(opens_generics);
        let called = generic || opened == Some(node!(rust "("));
        match before.node_name() {
            node!(rust ".") | node!(rust "::") | node!(rust "fn") => false,
            node!(rust "(") | node!(rust ",") => {
                let ends = matches!(after.node_name(), node!(rust ",") | node!(rust ")"));
                let passed = ends && among_arguments(*name);
                passed || called
            }
            _ => called,
        }
    });
    used.map(|[_, name, _]| *name).collect()
}

fn among_arguments(name: Node<'_>) -> bool {
    let brackets = name.parent();
    let taker = brackets.and_then(|brackets| brackets.prev_sibling());
    taker.is_some_and(identifier)
}

fn identifier(node: Node<'_>) -> bool {
    node.node_name() == node!(rust "identifier")
}

pub(super) fn inspect(source: &mut Source<'_>, call: Node<'_>) {
    let method = call
        .field(field!(rust "function"))
        .filter(|function| function.node_name() == node!(rust "field_expression"))
        .and_then(|function| function.field(field!(rust "field")));
    let Some(method) = method else {
        return;
    };
    let bare = call
        .field(field!(rust "arguments"))
        .is_some_and(|arguments| arguments.named_child_count() == 0);
    let propagated = bare && propagates(source, call);
    if propagated {
        push(source, method);
    }
}

pub(super) fn token(source: &mut Source<'_>, tokens: &[Node<'_>], index: usize) {
    let Some([dot, method, arguments, rest @ ..]) = tokens.get(index..) else {
        return;
    };
    let called =
        dot.node_name() == node!(rust ".") && method.node_name() == node!(rust "identifier");
    let bare = called && compact(source.text(*arguments)) == "()";
    let propagated = bare && token_propagates(source, rest);
    if propagated {
        push(source, *method);
    }
}

fn push(source: &mut Source<'_>, method: Node<'_>) {
    let call = PropagatedCall {
        method: source.text(method).to_owned(),
        line: method.start_position().row + 1,
    };
    source.output.propagated_calls.push(call);
}

fn token_propagates(source: &Source<'_>, rest: &[Node<'_>]) -> bool {
    let tried = rest
        .first()
        .is_some_and(|token| token.node_name() == node!(rust "?"));
    let converted = match rest {
        [dot, converter, arguments, ..] => {
            let mapped = dot.node_name() == node!(rust ".") && source.text(*converter) == "map_err";
            mapped && compact(source.text(*arguments)) == "(Into::into)"
        }
        _ => false,
    };
    tried || converted
}

fn propagates(source: &Source<'_>, call: Node<'_>) -> bool {
    let Some(parent) = call.parent() else {
        return false;
    };
    let tried = parent.node_name() == node!(rust "try_expression");
    if tried {
        return true;
    }
    let receiver = parent.node_name() == node!(rust "field_expression")
        && parent.field(field!(rust "value")) == Some(call);
    let converter = parent
        .field(field!(rust "field"))
        .is_some_and(|field| source.text(field) == "map_err");
    let arguments = parent
        .parent()
        .filter(|outer| receiver && converter && outer.node_name() == node!(rust "call_expression"))
        .and_then(|outer| outer.field(field!(rust "arguments")));
    arguments.is_some_and(|arguments| {
        let mut cursor = arguments.walk();
        let values: Vec<_> = arguments.named_children(&mut cursor).collect();
        matches!(values.as_slice(), [value] if compact(source.text(*value)) == "Into::into")
    })
}
