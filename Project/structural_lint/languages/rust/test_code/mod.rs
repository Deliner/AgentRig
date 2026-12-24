mod false_pass;
mod module_location;
mod shared_resource;
mod test_in_code_file;
mod test_placement;
mod tests_in_product;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::source_reading::Code;
use grammar_names::{Syntax, node};
use tree_sitter::Node;

pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    false_pass::inspect(node, source, output);
    match node.node_name() {
        node!(rust "attribute_item") => test_in_code_file::inspect(node, source, output),
        node!(rust "mod_item") => {
            test_placement::inspect(node, source, output);
            tests_in_product::inspect(node, source, output);
        }
        node!(rust "call_expression") => shared_resource::inspect(node, source, output),
        _ => {}
    }
}
