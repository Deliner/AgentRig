mod disabled_raii;
mod exposed_guard;
mod global_state;
mod guard_await;
mod paired_calls;
mod recursive_deletion;
mod unit_lock;
mod wrapper;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::Pair;
use crate::structural_lint::source_reading::Code;
use grammar_names::{Syntax, node};
use tree_sitter::Node;
pub(super) fn inspect(
    node: Node<'_>,
    source: Code<'_>,
    pairs: &[Pair],
    output: &mut Vec<Measurement>,
) {
    match node.node_name() {
        node!(rust "source_file") => wrapper::inspect(node, source, output),
        node!(rust "static_item") => global_state::inspect(node, source, output),
        node!(rust "macro_invocation") => global_state::macro_items(node, source, output),
        node!(rust "call_expression") => call(node, source, output),
        node!(rust "let_declaration") => guard_await::inspect(node, source, output),
        node!(rust "function_item") => exposed_guard::inspect(node, source, output),
        node!(rust "generic_type") => unit_lock::declared(node, source, output),
        node!(rust "block") => paired_calls::inspect(node, source, pairs, output),
        _ => {}
    }
}
pub(super) fn call(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    disabled_raii::inspect(node, source, output);
    recursive_deletion::inspect(node, source, output);
    unit_lock::constructed(node, source, output);
}
