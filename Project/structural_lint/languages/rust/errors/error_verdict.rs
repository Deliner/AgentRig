use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{
    Code, in_test_context, last_segment, sole, text, values,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const ERROR_ARMS: &[&str] = &["Err(_)", "Err(..)"];
const REPLACEMENTS: [&str; 5] = [
    "or",
    "or_else",
    "unwrap_or",
    "unwrap_or_else",
    "unwrap_or_default",
];

pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(function) = swallowing_function(node, source) else {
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
pub(super) fn judges(value: Node<'_>, source: Code<'_>) -> bool {
    let choice = std::iter::successors(value.parent(), |ancestor| ancestor.parent()).find(|node| {
        matches!(
            node.node_name(),
            node!(rust "match_expression") | node!(rust "if_expression")
        )
    });
    let judged = choice.filter(|choice| {
        std::iter::successors(value.parent(), |ancestor| ancestor.parent())
            .take_while(|part| part != choice)
            .all(|part| carries(part, source))
    });
    judged.is_some_and(|choice| {
        let body = choice.field(field!(rust "body")).map(values);
        body.unwrap_or_else(|| vec![choice])
            .into_iter()
            .any(|branch| swallowing_function(branch, source).is_some())
    })
}
fn carries(part: Node<'_>, source: Code<'_>) -> bool {
    match part.node_name() {
        node!(rust "parenthesized_expression")
        | node!(rust "await_expression")
        | node!(rust "reference_expression")
        | node!(rust "call_expression")
        | node!(rust "let_condition") => true,
        node!(rust "field_expression") => part
            .field(field!(rust "field"))
            .is_none_or(|name| !REPLACEMENTS.contains(&text(name, source))),
        _ => false,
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
    sole(arguments)
}
fn swallowing_function<'a>(node: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let (pattern, answer) = match node.node_name() {
        node!(rust "match_arm") => (
            node.field(field!(rust "pattern")),
            node.field(field!(rust "value")),
        ),
        node!(rust "if_expression") => (
            node.field(field!(rust "condition"))
                .and_then(|condition| condition.field(field!(rust "pattern"))),
            node.field(field!(rust "consequence")),
        ),
        _ => return None,
    };
    let swallowed = pattern.is_some_and(|pattern| error_pattern(pattern, source))
        && answer.is_some_and(|answer| answers(answer, source));
    swallowed.then(|| verdict_function(node, source)).flatten()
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
