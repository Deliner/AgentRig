use crate::structural_lint::languages::file_calls::{Item, imports};
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{
    Code, in_async_context, in_test_context, last_segment, text,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(function) = node.field(field!(rust "function")) else {
        return;
    };
    let Some(symbol) = blocking(function, source) else {
        return;
    };
    let reported = !in_test_context(node, source) && in_async_context(node);
    if reported {
        output.push(Measurement {
            kind: Kind::Reference(Reference::BlockingInAsync),
            line: node.start_position().row + 1,
            symbol: symbol.into(),
            actual: 1,
        });
    }
}
fn blocking<'a>(function: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    match function.node_name() {
        node!(rust "field_expression") => {
            let name = text(function.field(field!(rust "field"))?, source);
            (name == "block_on").then_some(name)
        }
        node!(rust "scoped_identifier") => {
            let name = last_segment(function, source);
            let threaded = function
                .field(field!(rust "path"))
                .is_some_and(|path| last_segment(path, source) == "thread");
            let sleeping = name == "sleep" && threaded;
            (name == "block_on" || sleeping).then_some(name)
        }
        node!(rust "identifier") => {
            let name = text(function, source);
            let sleeping = name == "sleep"
                && imports(
                    function,
                    &Item {
                        module: "thread",
                        name: "sleep",
                    },
                    source,
                );
            (name == "block_on" || sleeping).then_some(name)
        }
        node!(rust "generic_function") => {
            blocking(function.field(field!(rust "function"))?, source)
        }
        _ => None,
    }
}
