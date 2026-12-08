use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Signature};
use crate::structural_lint::source_reading::{
    Code, extern_member, in_test_context, text, trait_impl_member, type_name,
};
use grammar_names::{FieldName, NodeName, Syntax, field, node};
use tree_sitter::Node;

const SCALARS: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
    "f64", "char",
];
const CLIPPY_LOOKS_THROUGH: &[NodeName] = &[
    node!(rust "generic_type"),
    node!(rust "type_arguments"),
    node!(rust "reference_type"),
    node!(rust "pointer_type"),
    node!(rust "array_type"),
    node!(rust "tuple_type"),
    node!(rust "scoped_type_identifier"),
    node!(rust "bracketed_type"),
    node!(rust "qualified_type"),
    node!(rust "parameter"),
    node!(rust "parameters"),
];

// DECISION: D156
pub(super) fn alias(item: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let generic = item.field(field!(rust "type_parameters")).is_some();
    let Some(aliased) = (!generic)
        .then(|| item.field(field!(rust "type")))
        .flatten()
    else {
        return;
    };
    let primitive = match aliased.node_name() {
        node!(rust "primitive_type") => SCALARS.contains(&text(aliased, source)),
        node!(rust "type_identifier") => text(aliased, source) == "String",
        _ => false,
    };
    let allowed = !primitive || in_test_context(item, source);
    if allowed {
        return;
    }
    push(item, source, Signature::PrimitiveAlias, output);
}
// DECISION: D156
// DECISION: D162
// DECISION: D163
// DECISION: D164
pub(super) fn option(generic: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(argument) = option_argument(generic, source) else {
        return;
    };
    let flag =
        argument.node_name() == node!(rust "primitive_type") && text(argument, source) == "bool";
    let reported_elsewhere = clippy_checks(generic) || trait_sets_signature(generic);
    let nested = option_argument(argument, source).is_some()
        && !reported_elsewhere
        && option_argument_of_parent(generic, source).is_none();
    let reported = flag || nested;
    let allowed = !reported || in_test_context(generic, source);
    if allowed {
        return;
    }
    push(generic, source, Signature::AmbiguousOption, output);
}
fn option_argument<'a>(node: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let optional = type_name(node, source) == Some("Option");
    optional
        .then(|| node.field(field!(rust "type_arguments")))
        .flatten()
        .and_then(single_argument)
}
fn option_argument_of_parent<'a>(node: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let outer = node.parent()?.parent()?;
    option_argument(outer, source).filter(|argument| *argument == node)
}
// DECISION: D163
fn clippy_checks(generic: Node<'_>) -> bool {
    let mut node = generic;
    while let Some(parent) = node.parent() {
        match parent.node_name() {
            kind if CLIPPY_LOOKS_THROUGH.contains(&kind) => node = parent,
            node!(rust "field_declaration") | node!(rust "ordered_field_declaration_list") => {
                return true;
            }
            node!(rust "function_item")
            | node!(rust "function_signature_item")
            | node!(rust "const_item")
            | node!(rust "static_item") => {
                return checked_member(parent);
            }
            _ => return false,
        }
    }
    false
}
fn checked_member(item: Node<'_>) -> bool {
    !(trait_impl_member(item) || extern_member(item))
}
// DECISION: D164
fn trait_sets_signature(generic: Node<'_>) -> bool {
    let mut node = generic;
    while let Some(parent) = node.parent() {
        let Some(fields) = signature_fields(parent.node_name()) else {
            node = parent;
            continue;
        };
        let declared = fields
            .iter()
            .any(|field| parent.field(*field) == Some(node));
        return declared && trait_impl_member(parent);
    }
    false
}
fn signature_fields(kind: NodeName) -> Option<&'static [FieldName]> {
    match kind {
        node!(rust "function_item") => {
            Some(&[field!(rust "parameters"), field!(rust "return_type")])
        }
        node!(rust "const_item") => Some(&[field!(rust "type")]),
        _ => None,
    }
}
fn push(node: Node<'_>, source: Code<'_>, kind: Signature, output: &mut Vec<Measurement>) {
    output.push(Measurement {
        kind: Kind::Signature(kind),
        line: node.start_position().row + 1,
        symbol: node
            .field(field!(rust "name"))
            .map_or_else(|| text(node, source), |name| text(name, source))
            .into(),
        actual: 1,
    });
}
fn single_argument(arguments: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = arguments.walk();
    let types: Vec<_> = arguments
        .named_children(&mut cursor)
        .filter(|argument| !argument.is_extra() && argument.node_name() != node!(rust "lifetime"))
        .collect();
    let [argument] = types.as_slice() else {
        return None;
    };
    Some(*argument)
}
