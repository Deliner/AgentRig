use super::hidden_exit;
use super::length_subtraction;
use super::range_chain;
use super::repeated_classification;
use super::stale_check;
use super::unlabeled_exit;
use super::unsynced_rename;
use super::variant_equality;
use super::variant_list;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::source_reading::Code;
use grammar_names::{Syntax, node};
use tree_sitter::Node;

pub fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    match node.node_name() {
        node!(rust "break_expression") | node!(rust "continue_expression") => {
            unlabeled_exit::inspect(node, source, output)
        }
        node!(rust "binary_expression") => {
            length_subtraction::inspect(node, source, output);
            variant_equality::comparison(node, source, output);
        }
        node!(rust "macro_invocation") => variant_equality::matched(node, source, output),
        node!(rust "macro_rule") => hidden_exit::inspect(node, source, output),
        node!(rust "call_expression") => {
            stale_check::inspect(node, source, output);
            unsynced_rename::inspect(node, source, output);
        }
        node!(rust "array_expression") => variant_list::inspect(node, source, output),
        node!(rust "if_expression") => range_chain::chain(node, source, output),
        node!(rust "match_expression") => {
            range_chain::guards(node, source, output);
            repeated_classification::inspect(node, source, output);
        }
        _ => {}
    }
}
