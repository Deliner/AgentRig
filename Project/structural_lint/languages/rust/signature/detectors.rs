use super::constant_default;
use super::derived_trait;
use super::implicit_order;
use super::ord_equality;
use super::partial_impl;
use super::same_type;
use super::tuple_record;
use super::type_shape;
use super::untyped_conversion;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::source_reading::{Code, Project};
use grammar_names::{Syntax, node};
use tree_sitter::Node;

pub fn inspect(
    node: Node<'_>,
    source: Code<'_>,
    project: &dyn Project,
    output: &mut Vec<Measurement>,
) {
    match node.node_name() {
        node!(rust "source_file") => {
            ord_equality::inspect(node, source, output);
            derived_trait::unchecked_deserialize(node, source, output);
            derived_trait::open_checked_field(node, source, output);
        }
        node!(rust "struct_item") => {
            derived_trait::secret_debug(node, source, output);
            same_type::positions(node, source, output);
        }
        node!(rust "enum_variant") => same_type::positions(node, source, output),
        node!(rust "enum_item") => implicit_order::inspect(node, source, output),
        node!(rust "function_item") | node!(rust "function_signature_item") => {
            tuple_record::record_signature(node, source, project, output);
            same_type::parameters(node, source, output);
        }
        node!(rust "closure_expression") => {
            tuple_record::record_signature(node, source, project, output)
        }
        node!(rust "type_item") => type_shape::alias(node, source, output),
        node!(rust "generic_type") => type_shape::option(node, source, output),
        node!(rust "impl_item") => partial_impl::inspect(node, source, output),
        node!(rust "trait_item") => constant_default::inspect(node, source, output),
        node!(rust "let_declaration") => untyped_conversion::inspect(node, source, output),
        node!(rust "scoped_identifier") => untyped_conversion::trait_path(node, source, output),
        _ => {}
    }
}
