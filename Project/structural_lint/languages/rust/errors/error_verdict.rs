use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, in_test_context, last_segment, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const ERROR_ARMS: &[&str] = &["Err(_)", "Err(..)"];

// DECISION: D097
pub(super) fn match_arm(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let swallowed = node
        .field(field!(rust "pattern"))
        .is_some_and(|pattern| error_pattern(pattern, source))
        && node
            .field(field!(rust "value"))
            .is_some_and(|value| answers(value, source));
    if swallowed {
        report_verdict(node, source, output);
    }
}
pub(super) fn if_let(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let swallowed = node
        .field(field!(rust "condition"))
        .and_then(|condition| condition.field(field!(rust "pattern")))
        .is_some_and(|pattern| error_pattern(pattern, source))
        && node
            .field(field!(rust "consequence"))
            .is_some_and(|block| answers(block, source));
    if swallowed {
        report_verdict(node, source, output);
    }
}
pub(super) fn bool_result(annotation: Node<'_>, source: Code<'_>) -> bool {
    let generic = annotation.node_name() == node!(rust "generic_type");
    let other = !generic;
    if other {
        return false;
    }
    let result = annotation
        .field(field!(rust "type"))
        .is_some_and(|path| last_segment(path, source) == "Result");
    let flag = annotation
        .field(field!(rust "type_arguments"))
        .and_then(|arguments| arguments.named_child(0))
        .is_some_and(|first| {
            first.node_name() == node!(rust "primitive_type") && text(first, source) == "bool"
        });
    result && flag
}
pub(super) fn ok_argument<'a>(call: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let constructor = call.field(field!(rust "function")).is_some_and(|function| {
        function.node_name() == node!(rust "identifier") && text(function, source) == "Ok"
    });
    let arguments = constructor
        .then(|| call.field(field!(rust "arguments")))
        .flatten()?;
    let mut cursor = arguments.walk();
    let values: Vec<_> = arguments
        .named_children(&mut cursor)
        .filter(|child| !child.is_extra())
        .collect();
    match values.as_slice() {
        [value] => Some(*value),
        _ => None,
    }
}
fn report_verdict(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(function) = verdict_function(node, source) else {
        return;
    };
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(Reference::SilentError),
        line: node.start_position().row + 1,
        symbol: function.into(),
        actual: 1,
    });
}
fn error_pattern(pattern: Node<'_>, source: Code<'_>) -> bool {
    let compact: String = text(pattern, source).split_whitespace().collect();
    ERROR_ARMS.contains(&compact.as_str())
}
fn answers(node: Node<'_>, source: Code<'_>) -> bool {
    match node.node_name() {
        node!(rust "block")
        | node!(rust "expression_statement")
        | node!(rust "return_expression") => {
            let mut cursor = node.walk();
            let mut inner = node
                .named_children(&mut cursor)
                .filter(|child| !child.is_extra());
            let first = inner.next();
            let lone = inner.next().is_none();
            lone && first.is_some_and(|child| answers(child, source))
        }
        node!(rust "call_expression") => verdict_call(node, source),
        _ => false,
    }
}
fn verdict_call(node: Node<'_>, source: Code<'_>) -> bool {
    ok_argument(node, source)
        .is_some_and(|value| value.node_name() == node!(rust "boolean_literal"))
}
fn verdict_function<'a>(node: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let mut current = node.parent()?;
    loop {
        let boundary = current.node_name() == node!(rust "closure_expression");
        if boundary {
            return None;
        }
        let function = current.node_name() == node!(rust "function_item");
        if function {
            break;
        }
        current = current.parent()?;
    }
    let returns_verdict = current
        .field(field!(rust "return_type"))
        .is_some_and(|annotation| bool_result(annotation, source));
    let name = current.field(field!(rust "name"))?;
    returns_verdict.then_some(text(name, source))
}
