use super::collapsed_chain;
use super::discarded_result;
use super::error_verdict;
use super::file_outcome;
use super::process_success;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::source_reading::Code;
use grammar_names::{Syntax, node};
use tree_sitter::Node;

pub fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    match node.node_name() {
        node!(rust "call_expression") => {
            collapsed_chain::inspect(node, source, output);
            file_outcome::inspect(node, source, output);
        }
        node!(rust "match_arm") => error_verdict::match_arm(node, source, output),
        node!(rust "if_expression") => error_verdict::if_let(node, source, output),
        node!(rust "expression_statement") | node!(rust "let_declaration") => {
            discarded_result::inspect(node, source, output)
        }
        node!(rust "function_item") => process_success::inspect(node, source, output),
        _ => {}
    }
}
