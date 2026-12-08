use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{ControlFlow, Kind};
use crate::structural_lint::source_reading::{Code, in_test_context};
use grammar_names::{NodeName, Syntax, node};
use tree_sitter::Node;

const LOOPS: &[NodeName] = &[
    node!(rust "loop_expression"),
    node!(rust "while_expression"),
    node!(rust "for_expression"),
];
const BOUNDARIES: &[NodeName] = &[
    node!(rust "closure_expression"),
    node!(rust "function_item"),
    node!(rust "async_block"),
];

// DECISION: D155
pub(super) fn inspect(exit: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let mut cursor = exit.walk();
    let labeled = exit
        .named_children(&mut cursor)
        .any(|child| child.node_name() == node!(rust "label"));
    let nested =
        !labeled && enclosing_loop(exit).is_some_and(|inner| enclosing_loop(inner).is_some());
    let exempt = !nested || in_test_context(exit, source);
    if exempt {
        return;
    }
    let symbol = match exit.node_name() {
        node!(rust "continue_expression") => "continue",
        _ => "break",
    };
    output.push(Measurement {
        kind: Kind::ControlFlow(ControlFlow::UnlabeledExit),
        line: exit.start_position().row + 1,
        symbol: symbol.into(),
        actual: 1,
    });
}
fn enclosing_loop(node: Node<'_>) -> Option<Node<'_>> {
    let mut current = node.parent()?;
    loop {
        let kind = current.node_name();
        let boundary = BOUNDARIES.contains(&kind);
        if boundary {
            return None;
        }
        let found = LOOPS.contains(&kind);
        if found {
            return Some(current);
        }
        current = current.parent()?;
    }
}
