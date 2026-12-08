// DECISION: D125
use super::path_syntax::compact;
use crate::structural_lint::architecture::extraction::references::{PropagatedCall, Source};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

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
