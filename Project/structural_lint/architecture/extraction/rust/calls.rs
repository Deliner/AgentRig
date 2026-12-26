use super::path_syntax::compact;
use crate::structural_lint::architecture::extraction::references::{PropagatedCall, Source};
use crate::structural_lint::source_reading;
use grammar_names::{Syntax, field, node};
use std::collections::BTreeSet;
use tree_sitter::Node;

pub fn called(text: source_reading::Code<'_>, root: Node<'_>) -> BTreeSet<String> {
    let mut called = BTreeSet::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let children: Vec<_> = node.children(&mut node.walk()).collect();
        let names = match node.node_name() {
            node!(rust "call_expression") | node!(rust "generic_function") => {
                node.field(field!(rust "function")).into_iter().collect()
            }
            node!(rust "arguments") => children.clone(),
            node!(rust "token_tree") | node!(rust "token_repetition") => called_tokens(&children),
            _ => Vec::new(),
        };
        let names = names.into_iter().filter(|name| identifier(*name));
        called.extend(names.map(|name| compact(source_reading::text(name, text))));
        pending.extend(children);
    }
    called
}

fn called_tokens<'t>(tokens: &[Node<'t>]) -> Vec<Node<'t>> {
    let tokens: Vec<_> = tokens.iter().filter(|token| !token.is_extra()).collect();
    let calls = tokens.windows(2).enumerate().filter(|(index, pair)| {
        let before = index
            .checked_sub(1)
            .map(|before| tokens[before].node_name());
        let continues = matches!(
            before,
            Some(node!(rust ".") | node!(rust "::") | node!(rust "fn"))
        );
        let opened = pair[1].child(0).map(|bracket| bracket.node_name());
        opened == Some(node!(rust "(")) && !continues
    });
    calls.map(|(_, pair)| *pair[0]).collect()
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
