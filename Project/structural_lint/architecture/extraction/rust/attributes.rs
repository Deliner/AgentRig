use super::path_syntax::{compact, scope, string_literal};
use super::recording::record;
use crate::structural_lint::architecture::extraction::references::{RustMacro, Source, Target};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn inspect(source: &mut Source<'_>, node: Node<'_>) {
    let Some(attribute) = node
        .named_children(&mut node.walk())
        .find(|child| child.node_name() == node!(rust "attribute"))
    else {
        return;
    };
    let name = attribute
        .named_child(0)
        .map(|name| source.text(name))
        .unwrap_or("");
    match name {
        "derive" => derives(source, attribute),
        "serde" => serialization(source, attribute),
        "cfg" => {
            let unsupported = !attribute
                .field(field!(rust "arguments"))
                .is_some_and(|args| super::conditions::supported(&compact(source.text(args))));
            if unsupported {
                source.unsupported(node, "Rust conditional expansion is not analyzed");
            }
        }
        "default" => {}
        "path" => validate_module_path(source, attribute),
        _ => macro_attribute(source, node),
    }
}

// DECISION: D136
fn macro_attribute(source: &mut Source<'_>, node: Node<'_>) {
    let path = node
        .named_children(&mut node.walk())
        .find(|child| child.node_name() == node!(rust "attribute"))
        .and_then(|attribute| attribute_path(source, attribute))
        .unwrap_or_default();
    let builtin = matches!(
        path.as_str(),
        "allow"
            | "warn"
            | "deny"
            | "forbid"
            | "expect"
            | "doc"
            | "inline"
            | "cold"
            | "must_use"
            | "deprecated"
            | "repr"
            | "non_exhaustive"
            | "test"
            | "ignore"
            | "should_panic"
            | "track_caller"
            | "no_mangle"
            | "export_name"
    );
    if builtin {
        return;
    }
    let call = RustMacro {
        path,
        scope: scope(source, node),
        literal: None,
    };
    record(source, node, Target::RustMacro(call));
}

fn attribute_path(source: &Source<'_>, attribute: Node<'_>) -> Option<String> {
    let path = compact(source.text(attribute.named_child(0)?));
    let unsafe_wrapper = path == "unsafe";
    if unsafe_wrapper {
        let arguments = attribute.field(field!(rust "arguments"))?;
        let inner = arguments.named_child(0)?;
        return Some(compact(source.text(inner)));
    }
    Some(path)
}

fn validate_module_path(source: &mut Source<'_>, attribute: Node<'_>) {
    let node = attribute.parent().unwrap_or(attribute);
    let mut next = node.next_named_sibling();
    while next
        .is_some_and(|item| item.is_extra() || item.node_name() == node!(rust "attribute_item"))
    {
        next = next.and_then(|item| item.next_named_sibling());
    }
    let supported = node
        .parent()
        .is_some_and(|parent| parent.node_name() == node!(rust "source_file"))
        && next.is_some_and(|item| {
            item.node_name() == node!(rust "mod_item") && item.field(field!(rust "body")).is_none()
        })
        && attribute
            .field(field!(rust "value"))
            .and_then(|value| string_literal(source, value))
            .is_some();
    let unsupported = !supported;
    if unsupported {
        source.unsupported(
            node,
            "Rust path attributes require a literal on a file-level external module",
        );
    }
}

pub(super) fn module_path(source: &mut Source<'_>, node: Node<'_>) -> Option<String> {
    let mut previous = node.prev_named_sibling();
    let mut result = None;
    while let Some(item) = previous {
        let end_of_attributes =
            !item.is_extra() && item.node_name() != node!(rust "attribute_item");
        if end_of_attributes {
            break;
        }
        if let Some(attribute) = item.named_child(0) {
            let path = attribute
                .named_child(0)
                .is_some_and(|name| source.text(name) == "path");
            if path {
                let duplicate = result.is_some();
                if duplicate {
                    source.unsupported(item, "duplicate Rust module path attributes are ambiguous");
                }
                result = attribute
                    .field(field!(rust "value"))
                    .and_then(|value| string_literal(source, value));
            }
        }
        previous = item.prev_named_sibling();
    }
    result
}

fn groups(attribute: Node<'_>) -> Vec<Vec<Node<'_>>> {
    let Some(arguments) = attribute.field(field!(rust "arguments")) else {
        return Vec::new();
    };
    let mut groups = vec![Vec::new()];
    for child in arguments
        .children(&mut arguments.walk())
        .filter(|child| !child.is_extra())
    {
        match child.node_name() {
            node!(rust "(") | node!(rust ")") => {}
            node!(rust ",") => groups.push(Vec::new()),
            _ => {
                if let Some(group) = groups.last_mut() {
                    group.push(child);
                }
            }
        }
    }
    groups
        .into_iter()
        .filter(|group| !group.is_empty())
        .collect()
}

fn derives(source: &mut Source<'_>, attribute: Node<'_>) {
    for group in groups(attribute) {
        let path: String = group
            .iter()
            .map(|node| compact(source.text(*node)))
            .collect();
        record(
            source,
            attribute,
            Target::RustDerive {
                path,
                scope: scope(source, attribute),
            },
        );
    }
}

fn serialization(source: &mut Source<'_>, attribute: Node<'_>) {
    for group in groups(attribute) {
        let key = source.text(group[0]);
        let flag = group.len() == 1
            && matches!(
                key,
                "default" | "deny_unknown_fields" | "flatten" | "skip_deserializing" | "untagged"
            );
        if flag {
            continue;
        }
        let value = serde_value(source, &group);
        match value {
            Some((path, true)) => record(
                source,
                attribute,
                Target::RustPath {
                    path,
                    scope: scope(source, attribute),
                },
            ),
            Some((_, false)) => {}
            None => source.unsupported(
                attribute,
                "Serde attribute requires supported literal metadata or callback path",
            ),
        }
    }
}

fn serde_value(source: &Source<'_>, group: &[Node<'_>]) -> Option<(String, bool)> {
    let [key, equals, value] = group else {
        return None;
    };
    let invalid = equals.node_name() != node!(rust "=");
    if invalid {
        return None;
    }
    let key = source.text(*key);
    let callback = matches!(
        key,
        "default" | "skip_serializing_if" | "deserialize_with" | "serialize_with"
    );
    let label = matches!(key, "rename" | "rename_all" | "alias");
    let supported = callback || label;
    if supported {
        return string_literal(source, *value).map(|value| (value, callback));
    }
    None
}
