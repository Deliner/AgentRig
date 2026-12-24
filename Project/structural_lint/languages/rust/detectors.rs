use super::control_flow;
use super::debug_macros::assertion_macro;
use super::debug_macros::debug_macro;
use super::entry_table;
use super::errors;
use super::function_shape::declaration;
use super::justified_sites;
use super::macro_arguments::macro_body;
use super::naming;
use super::ownership;
use super::signature;
use super::std_forms;
use super::super_reach;
use super::test_code;
use crate::structural_lint::languages::neutral_metrics::{
    Analysis, Context, boolean_expression, comment, condition, credential, mixed_junction,
};
use crate::structural_lint::rule_identities::{Kind, Measurement, Reference, Structure};
use crate::structural_lint::source_reading::{Code, Project, in_test_context};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D017
// DECISION: D037
pub fn inspect(node: Node<'_>, source: Code<'_>, context: Context<'_>, analysis: &mut Analysis) {
    analysis.mixed_junctions.extend(mixed_junction(node));
    let output = &mut analysis.measurements;
    signature::inspect(node, source, context.project, output);
    ownership::inspect(node, source, context.pairs, output);
    control_flow::inspect(node, source, output);
    errors::inspect(node, source, output);
    naming::inspect(node, source, output);
    test_code::inspect(node, source, output);
    std_forms::inspect(node, source, output);
    by_name(node, source, context.project, output);
}

fn by_name(node: Node<'_>, source: Code<'_>, project: &dyn Project, output: &mut Vec<Measurement>) {
    match node.node_name() {
        node!(rust "source_file") => entry_table::inspect(node, source, output),
        node!(rust "line_comment") | node!(rust "block_comment") => comment(node, source, output),
        node!(rust "string_literal") | node!(rust "raw_string_literal") => {
            literal(node, source, output)
        }
        node!(rust "unsafe_block")
        | node!(rust "impl_item")
        | node!(rust "trait_item")
        | node!(rust "token_tree")
        | node!(rust "token_repetition") => {
            justified_sites::unsafe_site(node, source, output);
            justified_sites::definition_tokens(node, source, output);
            justified_sites::condition_tokens(node, source, output);
        }
        node!(rust "attribute_item") | node!(rust "inner_attribute_item") => {
            justified_sites::attribute(node, source, output)
        }
        node!(rust "static_item") => justified_sites::unsafe_site(node, source, output),
        node!(rust "macro_invocation") => invocation(node, source, output),
        node!(rust "call_expression") => call(node, source, output),
        node!(rust "scoped_identifier") => super_reach::inspect(node, source, output),
        node!(rust "use_wildcard") => wildcard_use(node, source, output),
        node!(rust "if_expression") => conditional(node, output),
        node!(rust "binary_expression") | node!(rust "let_chain") => {
            boolean_expression(node, output)
        }
        node!(rust "function_item")
        | node!(rust "function_signature_item")
        | node!(rust "closure_expression") => {
            declaration(node, source, project, output);
            justified_sites::unsafe_site(node, source, output);
        }
        _ => {}
    }
}

fn invocation(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    debug_macro(node, source, output);
    assertion_macro(node, source, output);
    justified_sites::panic_macro(node, source, output);
    justified_sites::condition_macro(node, source, output);
    macro_body(node, source, output);
}

fn literal(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    credential(node, source, output);
    let exempt = in_test_context(node, source);
    if exempt {
        return;
    }
    let first = node.start_position().row;
    output.push(Measurement {
        kind: Kind::Structure(Structure::EmbeddedText),
        line: first + 1,
        symbol: "literal".into(),
        actual: node.end_position().row - first + 1,
    });
}

pub(super) fn call(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    justified_sites::panic_call(node, source, output);
    std_forms::call(node, source, output);
    justified_sites::catch(node, source, output);
    justified_sites::blocking_call(node, source, output);
    justified_sites::shell_launch(node, source, output);
}

fn conditional(node: Node<'_>, output: &mut Vec<Measurement>) {
    let Some(test) = node.field(field!(rust "condition")) else {
        return;
    };
    let binding = test.node_name() == node!(rust "let_condition");
    if binding {
        return;
    }
    condition(test, output);
}

fn wildcard_use(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(Reference::WildcardImport),
        line: node.start_position().row + 1,
        symbol: "glob".into(),
        actual: 1,
    });
}
