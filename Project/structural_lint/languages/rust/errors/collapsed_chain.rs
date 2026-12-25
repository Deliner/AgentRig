use super::call_syntax::method_receiver;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, in_test_context, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(name) = collapsing_method(node, source) else {
        return;
    };
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(Reference::SilentError),
        line: node.start_position().row + 1,
        symbol: name.into(),
        actual: 1,
    });
}
pub(super) fn collapses(value: Node<'_>, source: Code<'_>) -> bool {
    std::iter::successors(value.parent(), |ancestor| ancestor.parent())
        .find(|ancestor| ancestor.node_name() == node!(rust "closure_expression"))
        .filter(|closure| ok_receiver(*closure, source) == Some(value))
        .and_then(|closure| closure.parent()?.parent())
        .is_some_and(|chain| collapsing_method(chain, source).is_some())
}
fn collapsing_method<'a>(call: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let function = call.field(field!(rust "function"))?;
    let field = function
        .field(field!(rust "field"))
        .filter(|field| field.node_name() == node!(rust "field_identifier"))?;
    let receiver = function.field(field!(rust "value"))?;
    let arguments = values(call.field(field!(rust "arguments"))?);
    let name = text(field, source);
    drops_error(name, &arguments, receiver, source).then_some(name)
}
fn drops_error(name: &str, arguments: &[Node<'_>], receiver: Node<'_>, source: Code<'_>) -> bool {
    match (name, arguments) {
        ("flatten", []) => {
            read_dir_rooted(receiver, source) || method_receiver(receiver, "ok", source).is_some()
        }
        ("map_while", [argument]) => {
            result_ok(*argument, source) && read_dir_rooted(receiver, source)
        }
        ("filter_map" | "flat_map", [argument]) => {
            let clippy = lines_call(receiver, source) && plain_ok(*argument, source);
            result_ok(*argument, source) && !clippy
        }
        ("ok" | "unwrap_or_default", []) | ("unwrap_or" | "unwrap_or_else", [_]) => {
            method_receiver(receiver, "join", source).is_some()
        }
        _ => false,
    }
}
fn result_ok(argument: Node<'_>, source: Code<'_>) -> bool {
    ok_path(argument, source) || ok_receiver(argument, source).is_some()
}
fn ok_path(argument: Node<'_>, source: Code<'_>) -> bool {
    argument.node_name() == node!(rust "scoped_identifier")
        && text(argument, source) == "Result::ok"
}
fn ok_receiver<'a>(argument: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let closure = argument.node_name() == node!(rust "closure_expression");
    let parameters = closure
        .then(|| argument.field(field!(rust "parameters")))
        .flatten()?;
    let body = argument
        .field(field!(rust "body"))
        .filter(|_| parameters.named_child_count() == 1)?;
    let empty = body
        .field(field!(rust "arguments"))
        .is_some_and(|arguments| arguments.named_child_count() == 0);
    let function = body
        .field(field!(rust "function"))
        .filter(|_| body.node_name() == node!(rust "call_expression") && empty)?;
    let ok = function
        .field(field!(rust "field"))
        .is_some_and(|field| text(field, source) == "ok");
    ok.then(|| function.field(field!(rust "value"))).flatten()
}
fn lines_call(receiver: Node<'_>, source: Code<'_>) -> bool {
    receiver.node_name() == node!(rust "call_expression")
        && receiver
            .field(field!(rust "function"))
            .is_some_and(|function| {
                function.node_name() == node!(rust "field_expression")
                    && callee_name(function, source) == Some("lines")
            })
}
fn plain_ok(argument: Node<'_>, source: Code<'_>) -> bool {
    let parameter = argument
        .field(field!(rust "parameters"))
        .and_then(|parameters| parameters.named_child(0));
    let itself =
        ok_receiver(argument, source)
            .zip(parameter)
            .is_some_and(|(receiver, parameter)| {
                receiver.node_name() == node!(rust "identifier")
                    && text(receiver, source) == text(parameter, source)
            });
    ok_path(argument, source) || itself
}
fn read_dir_rooted(receiver: Node<'_>, source: Code<'_>) -> bool {
    let mut current = receiver;
    while let Some(inner) = unwrapped(current, source) {
        current = inner;
    }
    let call = current.node_name() == node!(rust "call_expression");
    call && current
        .field(field!(rust "function"))
        .is_some_and(|function| callee_name(function, source) == Some("read_dir"))
}
fn unwrapped<'a>(node: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let propagated = node.node_name() == node!(rust "try_expression");
    if propagated {
        return node.named_child(0);
    }
    let call = node.node_name() == node!(rust "call_expression");
    let other = !call;
    if other {
        return None;
    }
    let function = node.field(field!(rust "function"))?;
    let adapter = function.node_name() == node!(rust "field_expression")
        && callee_name(function, source) == Some("into_iter");
    if adapter {
        return function.field(field!(rust "value"));
    }
    None
}
fn callee_name<'a>(function: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    match function.node_name() {
        node!(rust "identifier") => Some(text(function, source)),
        node!(rust "scoped_identifier") => function
            .field(field!(rust "name"))
            .map(|name| text(name, source)),
        node!(rust "field_expression") => function
            .field(field!(rust "field"))
            .map(|field| text(field, source)),
        _ => None,
    }
}
