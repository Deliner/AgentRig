use crate::structural_lint::languages::file_calls::{ends_in_failure, own_nodes};
use crate::structural_lint::source_reading::{Code, descendants, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn arm_loses_error(arm: Node<'_>, source: Code<'_>) -> bool {
    let whole = arm.field(field!(rust "pattern"));
    let Some(pattern) = whole.and_then(|whole| whole.child(0)) else {
        return false;
    };
    let guard = whole.and_then(|whole| whole.field(field!(rust "condition")));
    let answer = arm.field(field!(rust "value"));
    let read: Vec<_> = guard.into_iter().chain(answer).collect();
    catches_error(pattern, source) && unread(pattern, &read, source) && answers(answer, source)
}

pub(super) fn branch_loses_error(
    pattern: Node<'_>,
    branch: Option<Node<'_>>,
    source: Code<'_>,
) -> bool {
    let read: Vec<_> = branch.into_iter().collect();
    catches_error(pattern, source) && unread(pattern, &read, source) && answers(branch, source)
}

pub(super) fn closure_loses_error(closure: Node<'_>, source: Code<'_>) -> bool {
    let written = closure.node_name() == node!(rust "closure_expression");
    let body = closure.field(field!(rust "body"));
    let read: Vec<_> = body.into_iter().collect();
    let parameter = closure
        .field(field!(rust "parameters"))
        .and_then(|parameters| values(parameters).into_iter().next());
    let ignored = parameter.is_none_or(|parameter| {
        let pattern = parameter.field(field!(rust "pattern"));
        unread(pattern.unwrap_or(parameter), &read, source)
    });
    written && ignored && answers(body, source)
}

pub(super) fn success(pattern: Node<'_>, source: Code<'_>) -> bool {
    constructor(pattern, source).is_some_and(|name| ["Ok", "Some"].contains(&name))
}

pub(super) fn answers(branch: Option<Node<'_>>, source: Code<'_>) -> bool {
    branch.is_none_or(|branch| {
        own_nodes(branch)
            .into_iter()
            .all(|node| !ends_in_failure(node, source))
    })
}

pub(super) fn mentions(scope: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let shown = [format!("{{{name}}}"), format!("{{{name}:")];
    descendants(scope).into_iter().any(|node| {
        let written = text(node, source);
        let literal = node.node_name() == node!(rust "string_content");
        if literal {
            return shown.iter().any(|form| written.contains(form));
        }
        written == name
    })
}

fn catches_error(pattern: Node<'_>, source: Code<'_>) -> bool {
    match pattern.node_name() {
        node!(rust "or_pattern") => values(pattern)
            .into_iter()
            .any(|part| catches_error(part, source)),
        node!(rust "tuple_struct_pattern") => {
            constructor(pattern, source) == Some("Err")
                && values(pattern).into_iter().skip(1).all(open)
        }
        _ => open(pattern),
    }
}

fn open(pattern: Node<'_>) -> bool {
    matches!(
        pattern.node_name(),
        node!(rust "identifier") | node!(rust "_") | node!(rust "remaining_field_pattern")
    )
}

fn unread(pattern: Node<'_>, scopes: &[Node<'_>], source: Code<'_>) -> bool {
    descendants(pattern)
        .into_iter()
        .filter(|part| part.node_name() == node!(rust "identifier"))
        .map(|part| text(part, source))
        .filter(|name| !name.starts_with(char::is_uppercase))
        .all(|name| !scopes.iter().any(|scope| mentions(*scope, name, source)))
}

fn constructor<'a>(pattern: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let named = pattern.node_name() == node!(rust "tuple_struct_pattern");
    named
        .then(|| pattern.field(field!(rust "type")))
        .flatten()
        .map(|path| last_segment(path, source))
}
