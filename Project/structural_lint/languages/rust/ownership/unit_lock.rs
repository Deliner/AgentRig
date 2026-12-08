use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Ownership};
use crate::structural_lint::source_reading::{Code, in_test_context, last_segment, sole, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const LOCKS: &[&str] = &["Mutex", "RwLock"];

// DECISION: D155
pub(super) fn declared(generic: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(lock) = generic
        .field(field!(rust "type"))
        .map(|path| last_segment(path, source))
        .filter(|name| LOCKS.contains(name))
    else {
        return;
    };
    let unit = generic
        .field(field!(rust "type_arguments"))
        .is_some_and(|arguments| {
            sole(arguments).is_some_and(|inner| inner.node_name() == node!(rust "unit_type"))
        });
    if unit {
        report(generic, lock, source, output);
    }
}
pub(super) fn constructed(call: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(function) = call
        .field(field!(rust "function"))
        .filter(|function| function.node_name() == node!(rust "scoped_identifier"))
    else {
        return;
    };
    let constructor = function
        .field(field!(rust "name"))
        .is_some_and(|name| text(name, source) == "new");
    let Some(lock) = function
        .field(field!(rust "path"))
        .map(|path| last_segment(path, source))
        .filter(|name| constructor && LOCKS.contains(name))
    else {
        return;
    };
    let unit = call
        .field(field!(rust "arguments"))
        .is_some_and(|arguments| {
            sole(arguments).is_some_and(|inner| inner.node_name() == node!(rust "unit_expression"))
        });
    let flagged = unit && inferred(call);
    if flagged {
        report(call, lock, source, output);
    }
}
fn inferred(call: Node<'_>) -> bool {
    let mut current = call;
    while let Some(parent) = current.parent() {
        match parent.node_name() {
            node!(rust "arguments") | node!(rust "call_expression") => current = parent,
            node!(rust "let_declaration") => return parent.field(field!(rust "type")).is_none(),
            _ => return false,
        }
    }
    false
}
fn report(node: Node<'_>, lock: &str, source: Code<'_>, output: &mut Vec<Measurement>) {
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Ownership(Ownership::UnitLock),
        line: node.start_position().row + 1,
        symbol: lock.into(),
        actual: 1,
    });
}
