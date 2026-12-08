use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{ControlFlow, Kind};
use crate::structural_lint::source_reading::{Code, descendants, in_test_context, text, type_name};
use grammar_names::{Syntax, field, node};
use std::iter::successors;
use tree_sitter::Node;

// DECISION: D181
pub(super) fn inspect(array: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(owner) = listed_enum(array, source) else {
        return;
    };
    let allowed = in_test_context(array, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::ControlFlow(ControlFlow::VariantList),
        line: array.start_position().row + 1,
        symbol: owner.into(),
        actual: 1,
    });
}
fn listed_enum<'a>(array: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let repeated = array
        .children(&mut array.walk())
        .any(|child| child.node_name() == node!(rust ";"));
    let elements: Vec<_> = array
        .named_children(&mut array.walk())
        .filter(|element| {
            !element.is_extra() && element.node_name() != node!(rust "attribute_item")
        })
        .collect();
    let short = repeated || elements.len() < 3;
    if short {
        return None;
    }
    let variants = elements
        .iter()
        .map(|element| variant(*element, source))
        .collect::<Option<Vec<_>>>()?;
    let (owner, _) = *variants.first()?;
    let shared = variants.iter().all(|(name, _)| *name == owner);
    let names: Vec<_> = variants.iter().map(|(_, name)| *name).collect();
    let complete = shared && declared(array, owner, &names, source);
    complete.then_some(owner)
}
fn variant<'a>(element: Node<'_>, source: Code<'a>) -> Option<(&'a str, &'a str)> {
    let scoped = element.node_name() == node!(rust "scoped_identifier");
    let path = element
        .field(field!(rust "path"))
        .filter(|path| scoped && path.node_name() == node!(rust "identifier"))?;
    let name = text(element.field(field!(rust "name"))?, source);
    let owner = match text(path, source) {
        "Self" => successors(path.parent(), Node::parent)
            .find(|node| node.node_name() == node!(rust "impl_item"))
            .and_then(|item| item.field(field!(rust "type")))
            .and_then(|implemented| type_name(implemented, source))?,
        named => named,
    };
    Some((owner, name))
}
fn declared(array: Node<'_>, owner: &str, names: &[&str], source: Code<'_>) -> bool {
    successors(Some(array), Node::parent)
        .last()
        .is_some_and(|root| {
            descendants(root)
                .into_iter()
                .filter(|node| node.node_name() == node!(rust "enum_item"))
                .filter(|item| {
                    item.field(field!(rust "name"))
                        .is_some_and(|name| text(name, source) == owner)
                })
                .any(|item| unit_variants(item, source) == names)
        })
}
fn unit_variants<'a>(item: Node<'_>, source: Code<'a>) -> Vec<&'a str> {
    let Some(body) = item.field(field!(rust "body")) else {
        return Vec::new();
    };
    body.named_children(&mut body.walk())
        .filter(|variant| {
            variant.node_name() == node!(rust "enum_variant")
                && variant.field(field!(rust "body")).is_none()
        })
        .filter_map(|variant| variant.field(field!(rust "name")))
        .map(|name| text(name, source))
        .collect()
}
