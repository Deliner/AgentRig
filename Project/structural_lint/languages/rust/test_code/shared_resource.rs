use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{
    Code, in_test_context, last_segment, text, zero_literal,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D181
pub(super) fn inspect(call: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let product = !in_test_context(call, source);
    let skipped = product || !fixed_bind(call, source);
    if skipped {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(Reference::FixedTestPort),
        line: call.start_position().row + 1,
        symbol: "bind".into(),
        actual: 1,
    });
}
fn fixed_bind(call: Node<'_>, source: Code<'_>) -> bool {
    let Some(function) = call
        .field(field!(rust "function"))
        .filter(|function| function.node_name() == node!(rust "scoped_identifier"))
    else {
        return false;
    };
    let owner = function
        .field(field!(rust "path"))
        .map(|path| last_segment(path, source));
    let socket = matches!(owner, Some("TcpListener" | "UdpSocket"));
    let bound = socket && last_segment(function, source) == "bind";
    let address = call.field(field!(rust "arguments")).and_then(|arguments| {
        arguments
            .named_children(&mut arguments.walk())
            .find(|argument| !argument.is_extra())
    });
    bound && address.is_some_and(|address| fixed_port(address, source))
}
fn fixed_port(address: Node<'_>, source: Code<'_>) -> bool {
    match address.node_name() {
        node!(rust "string_literal") | node!(rust "raw_string_literal") => address
            .named_child(0)
            .and_then(|content| text(content, source).rsplit_once(':'))
            .is_some_and(|(_, port)| port.parse::<u16>().is_ok_and(|port| port != 0)),
        node!(rust "tuple_expression") => address
            .named_children(&mut address.walk())
            .filter(|part| !part.is_extra())
            .nth(1)
            .is_some_and(|port| {
                port.node_name() == node!(rust "integer_literal") && !zero_literal(port, source)
            }),
        _ => false,
    }
}
