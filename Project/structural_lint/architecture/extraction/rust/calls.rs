use super::facts::PropagatedCall;
use crate::structural_lint::source_reading::{Code, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn called(call: Node<'_>, source: Code<'_>) -> Option<PropagatedCall> {
    let function = call.field(field!(rust "function"))?;
    let of_a_value = function.node_name() == node!(rust "field_expression");
    let method = function.field(field!(rust "field"));
    let arguments = call.field(field!(rust "arguments"))?;
    let bare = of_a_value && arguments.named_child_count() == 0;
    let propagated = bare && propagates(call, source);
    method
        .filter(|_| propagated)
        .map(|method| of(method, source))
}

pub(super) fn in_tokens(tree: Node<'_>, source: Code<'_>) -> Vec<PropagatedCall> {
    let mut cursor = tree.walk();
    let tokens = tree.children(&mut cursor).filter(|token| !token.is_extra());
    let tokens = Vec::from_iter(tokens);
    let calls = tokens.windows(4).enumerate().filter_map(|(index, called)| {
        let [dot, method, arguments, _] = called else {
            return None;
        };
        let named =
            dot.node_name() == node!(rust ".") && method.node_name() == node!(rust "identifier");
        let bare = named && compact(*arguments, source) == "()";
        let rest = tokens.get(index + 3..)?;
        let propagated = bare && tokens_propagate(rest, source);
        propagated.then(|| of(*method, source))
    });
    calls.collect()
}

fn of(method: Node<'_>, source: Code<'_>) -> PropagatedCall {
    PropagatedCall {
        method: text(method, source).to_owned(),
        line: method.start_position().row + 1,
    }
}

fn compact(node: Node<'_>, source: Code<'_>) -> String {
    text(node, source).split_whitespace().collect()
}

fn tokens_propagate(rest: &[Node<'_>], source: Code<'_>) -> bool {
    let tried = rest
        .first()
        .is_some_and(|token| token.node_name() == node!(rust "?"));
    let converted = match rest {
        [dot, converter, arguments, ..] => {
            let mapped =
                dot.node_name() == node!(rust ".") && text(*converter, source) == "map_err";
            mapped && compact(*arguments, source) == "(Into::into)"
        }
        _ => false,
    };
    tried || converted
}

fn propagates(call: Node<'_>, source: Code<'_>) -> bool {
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
        .is_some_and(|field| text(field, source) == "map_err");
    let arguments = parent
        .parent()
        .filter(|outer| receiver && converter && outer.node_name() == node!(rust "call_expression"))
        .and_then(|outer| outer.field(field!(rust "arguments")));
    arguments.is_some_and(|arguments| {
        let mut cursor = arguments.walk();
        let values = Vec::from_iter(arguments.named_children(&mut cursor));
        matches!(values.as_slice(), [value] if compact(*value, source) == "Into::into")
    })
}
