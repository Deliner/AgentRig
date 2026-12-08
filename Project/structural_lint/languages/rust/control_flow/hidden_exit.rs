use crate::structural_lint::languages::neutral_metrics::reparse;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{ControlFlow, Kind};
use crate::structural_lint::source_reading::{Code, in_test_context, text};
use grammar_names::{NodeName, Syntax, field, node};
use std::path::Path;
use tree_sitter::Node;

type Exit = (NodeName, &'static str);

const EXIT_WORDS: [&str; 11] = [
    "bail",
    "ensure",
    "require",
    "return",
    "try",
    "break",
    "continue",
    "exit",
    "throw",
    "fail",
    "propagate",
];
const BOUNDARIES: [NodeName; 3] = [
    node!(rust "closure_expression"),
    node!(rust "function_item"),
    node!(rust "async_block"),
];
const LOOPS: [NodeName; 3] = [
    node!(rust "loop_expression"),
    node!(rust "while_expression"),
    node!(rust "for_expression"),
];
const FUNCTION_EXITS: [Exit; 2] = [
    (node!(rust "return_expression"), "return"),
    (node!(rust "try_expression"), "?"),
];
const LOOP_EXITS: [Exit; 2] = [
    (node!(rust "break_expression"), "break"),
    (node!(rust "continue_expression"), "continue"),
];

// DECISION: D171
pub(super) fn inspect(rule: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(transcriber) = rule.field(field!(rust "right")) else {
        return;
    };
    let skipped = in_test_context(rule, source) || exit_named(rule, source);
    if skipped {
        return;
    }
    let Some(body) = blanked(transcriber, source) else {
        return;
    };
    let fragment = ["fn probe()", &body].concat();
    let Some(parsed) = reparse(Path::new("macro.rs"), &fragment) else {
        return;
    };
    let Some(block) = parsed
        .root_node()
        .named_child(0)
        .and_then(|probe| probe.field(field!(rust "body")))
    else {
        return;
    };
    let mut exits = Vec::new();
    collect(block, &LOOP_EXITS, &mut exits);
    for (exit, symbol) in exits {
        output.push(Measurement {
            kind: Kind::ControlFlow(ControlFlow::HiddenExit),
            line: transcriber.start_position().row + exit.start_position().row + 1,
            symbol: symbol.into(),
            actual: 1,
        });
    }
}
fn exit_named(rule: Node<'_>, source: Code<'_>) -> bool {
    rule.parent()
        .and_then(|definition| definition.field(field!(rust "name")))
        .is_some_and(|name| {
            text(name, source)
                .split('_')
                .any(|part| EXIT_WORDS.contains(&part))
        })
}
fn collect<'a>(node: Node<'a>, leaving: &[Exit], exits: &mut Vec<(Node<'a>, &'static str)>) {
    let kind = node.node_name();
    let exit = FUNCTION_EXITS
        .iter()
        .chain(leaving)
        .find(|(exit, _)| *exit == kind);
    if let Some(&(_, symbol)) = exit {
        exits.push((node, symbol));
    }
    let looping = LOOPS.contains(&kind);
    let inner = if looping { &[] } else { leaving };
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        let bounded = BOUNDARIES.contains(&child.node_name());
        if bounded {
            continue;
        }
        collect(child, inner, exits);
    }
}
fn blanked(transcriber: Node<'_>, source: Code<'_>) -> Option<String> {
    let start = transcriber.start_byte();
    let text = source.as_str().get(start..transcriber.end_byte())?;
    let mut bytes = text.as_bytes().to_vec();
    let mut spans = Vec::new();
    markers(transcriber, &mut spans);
    for (from, to) in spans {
        let span = bytes.get_mut(from.checked_sub(start)?..to.checked_sub(start)?)?;
        for byte in span.iter_mut().filter(|byte| **byte != b'\n') {
            *byte = b' ';
        }
    }
    *bytes.first_mut()? = b'{';
    *bytes.last_mut()? = b'}';
    String::from_utf8(bytes).ok()
}
fn markers(node: Node<'_>, spans: &mut Vec<(usize, usize)>) {
    let variable = node.node_name() == node!(rust "metavariable");
    if variable {
        spans.push((node.start_byte(), node.start_byte() + 1));
    }
    let repeated = node.node_name() == node!(rust "token_repetition");
    if repeated {
        repetition(node, spans);
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        markers(child, spans);
    }
}
fn repetition(node: Node<'_>, spans: &mut Vec<(usize, usize)>) {
    let mut cursor = node.walk();
    let children: Vec<_> = node.children(&mut cursor).collect();
    let close = children
        .iter()
        .position(|child| child.node_name() == node!(rust ")"));
    for (index, child) in children.iter().enumerate() {
        let opening = index < 2;
        let closing = close.is_some_and(|close| index >= close);
        let blank = opening || closing;
        if blank {
            spans.push((child.start_byte(), child.end_byte()));
        }
    }
}
