use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Ownership};
use crate::structural_lint::source_reading::{
    Code, in_test_context, last_segment, scope_boundary, text,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D117
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(name) = guard(node, source) else {
        return;
    };
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    let held = held_across_await(node, name, source);
    if held {
        output.push(Measurement {
            kind: Kind::Ownership(Ownership::GuardAcrossAwait),
            line: node.start_position().row + 1,
            symbol: name.into(),
            actual: 1,
        });
    }
}
fn guard<'a>(binding: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let pattern = binding.field(field!(rust "pattern"))?;
    let value = binding.field(field!(rust "value"))?;
    let named = pattern.node_name() == node!(rust "identifier");
    let locked = named && locking(value, source) && !awaits(value);
    locked.then(|| text(pattern, source))
}
fn locking(value: Node<'_>, source: Code<'_>) -> bool {
    let mut current = Some(value);
    while let Some(node) = current {
        let (receiver, name) = match node.node_name() {
            node!(rust "try_expression") => (node.named_child(0), "?"),
            _ => method(node, source).map_or((None, ""), |(inner, name)| (Some(inner), name)),
        };
        let bare = node
            .field(field!(rust "arguments"))
            .is_some_and(|arguments| arguments.named_child_count() == 0);
        let lock = bare && matches!(name, "lock" | "read" | "write");
        if lock {
            return true;
        }
        let unwrapped = matches!(name, "?" | "unwrap" | "expect" | "unwrap_or_else");
        current = receiver.filter(|_| unwrapped);
    }
    false
}
fn method<'a, 'b>(call: Node<'a>, source: Code<'b>) -> Option<(Node<'a>, &'b str)> {
    let function = call.field(field!(rust "function"))?;
    let field = function.field(field!(rust "field"))?;
    let receiver = function.field(field!(rust "value"))?;
    let selected = call.node_name() == node!(rust "call_expression")
        && function.node_name() == node!(rust "field_expression");
    selected.then(|| (receiver, text(field, source)))
}
fn held_across_await(binding: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let scoped = binding
        .parent()
        .is_some_and(|block| block.node_name() == node!(rust "block"));
    let mut next = scoped.then(|| binding.next_named_sibling()).flatten();
    while let Some(statement) = next {
        let released = dropped(statement, name, source);
        if released {
            return false;
        }
        let suspended = awaits(statement);
        if suspended {
            return true;
        }
        next = statement.next_named_sibling();
    }
    false
}
fn dropped(statement: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let call = statement.named_child(0);
    let function = call.and_then(|call| call.field(field!(rust "function")));
    let arguments = call.and_then(|call| call.field(field!(rust "arguments")));
    let path = function.filter(|path| {
        matches!(
            path.node_name(),
            node!(rust "identifier") | node!(rust "scoped_identifier")
        )
    });
    let drop = path.is_some_and(|path| last_segment(path, source) == "drop");
    let guard = arguments.is_some_and(|arguments| {
        let single = arguments.named_child_count() == 1;
        single
            && arguments
                .named_child(0)
                .is_some_and(|value| text(value, source) == name)
    });
    statement.node_name() == node!(rust "expression_statement") && drop && guard
}
fn awaits(node: Node<'_>) -> bool {
    let nested = scope_boundary(node);
    if nested {
        return false;
    }
    let keyword = node.node_name() == node!(rust "await");
    let mut cursor = node.walk();
    keyword || node.children(&mut cursor).any(awaits)
}
