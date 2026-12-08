use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, in_test_context, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D090
// DECISION: D099
// DECISION: D114
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let binding = node.node_name() == node!(rust "let_declaration");
    let symbol = if binding {
        let wildcard = node
            .field(field!(rust "pattern"))
            .is_some_and(|pattern| pattern.node_name() == node!(rust "_"));
        node.field(field!(rust "value"))
            .filter(|value| wildcard && spawned(*value, source))
            .map(|_| "spawn")
    } else {
        let mut cursor = node.walk();
        let inner = node
            .named_children(&mut cursor)
            .find(|child| !child.is_extra());
        inner.and_then(|inner| {
            discarded_method(inner, source).or_else(|| spawned(inner, source).then_some("spawn"))
        })
    };
    let Some(symbol) = symbol else {
        return;
    };
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(Reference::DiscardedResult),
        line: node.start_position().row + 1,
        symbol: symbol.into(),
        actual: 1,
    });
}
fn discarded_method<'a>(inner: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let propagated = inner.node_name() == node!(rust "try_expression");
    let call = if propagated {
        inner.named_child(0)?
    } else {
        inner
    };
    let other = call.node_name() != node!(rust "call_expression");
    if other {
        return None;
    }
    let field = call
        .field(field!(rust "function"))?
        .field(field!(rust "field"))?;
    let unnamed = field.node_name() != node!(rust "field_identifier");
    if unnamed {
        return None;
    }
    let name = text(field, source);
    let dropped = if propagated {
        let nullary = call.field(field!(rust "arguments"))?.named_child_count() == 0;
        ["status", "output"].contains(&name) && nullary
    } else {
        ["ok", "err", "map", "and_then", "map_or", "map_or_else"].contains(&name)
    };
    dropped.then_some(name)
}
// DECISION: D155
fn spawned(value: Node<'_>, source: Code<'_>) -> bool {
    let mut current = value;
    loop {
        let propagated = current.node_name() == node!(rust "try_expression");
        if propagated {
            let Some(inner) = current.named_child(0) else {
                return false;
            };
            current = inner;
            continue;
        }
        let Some(function) = current
            .field(field!(rust "function"))
            .filter(|_| current.node_name() == node!(rust "call_expression"))
        else {
            return false;
        };
        let name = match function.node_name() {
            node!(rust "identifier") => text(function, source),
            node!(rust "scoped_identifier") | node!(rust "field_expression") => function
                .field(field!(rust "name"))
                .or_else(|| function.field(field!(rust "field")))
                .map_or("", |name| text(name, source)),
            _ => "",
        };
        let unwrapped = matches!(name, "unwrap" | "expect")
            && function.node_name() == node!(rust "field_expression");
        let Some(receiver) = unwrapped
            .then(|| function.field(field!(rust "value")))
            .flatten()
        else {
            return name == "spawn";
        };
        current = receiver;
    }
}
