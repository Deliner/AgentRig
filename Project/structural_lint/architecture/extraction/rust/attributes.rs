use super::conditions;
use super::path_syntax::{Attribute, compact, groups, scope, string_literal};
use super::recording::record;
use super::standard_attributes::standard;
use crate::structural_lint::architecture::extraction::references::{
    PathEnd, RustMacro, Source, Target, WrittenIn,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn inspect(source: &mut Source<'_>, item: Node<'_>) {
    conditions::of_the_file(source, item);
    let Some(attribute) = Attribute::written(source, item) else {
        return;
    };
    let module_path = attribute.path == "path";
    if module_path {
        validate_module_path(source, item, &attribute);
    } else {
        for applied in attribute.applied(source) {
            analyze(source, &applied);
        }
    }
}

// DECISION: D136
fn analyze(source: &mut Source<'_>, attribute: &Attribute<'_>) {
    match attribute.path.as_str() {
        "path" => source.unsupported(
            attribute.start,
            "the path of a Rust module file is set under a condition",
        ),
        "derive" => derives(source, attribute),
        "serde" => serialization(source, attribute),
        "cfg" => condition(source, attribute),
        "default" => {}
        path if standard(path) => {}
        path => {
            let call = RustMacro {
                path: path.to_owned(),
                scope: scope(source, attribute.start),
                literal: None,
                brought: Vec::new(),
            };
            record(source, attribute.start, Target::RustMacro(call));
        }
    }
}

fn condition(source: &mut Source<'_>, attribute: &Attribute<'_>) {
    let unsupported = !conditions::analyzed(source, attribute);
    if unsupported {
        source.unsupported(
            attribute.start,
            "Rust conditional expansion is not analyzed",
        );
    }
}

fn validate_module_path(source: &mut Source<'_>, node: Node<'_>, attribute: &Attribute<'_>) {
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
            .value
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
        if let Some(attribute) = Attribute::written(source, item) {
            let path = attribute.path == "path";
            if path {
                let duplicate = result.is_some();
                if duplicate {
                    source.unsupported(item, "duplicate Rust module path attributes are ambiguous");
                }
                result = attribute
                    .value
                    .and_then(|value| string_literal(source, value));
            }
        }
        previous = item.prev_named_sibling();
    }
    result
}

fn derives(source: &mut Source<'_>, attribute: &Attribute<'_>) {
    for group in groups(attribute) {
        let path: String = group
            .iter()
            .map(|node| compact(source.text(*node)))
            .collect();
        record(
            source,
            attribute.start,
            Target::RustDerive {
                path,
                scope: scope(source, attribute.start),
            },
        );
    }
}

fn serialization(source: &mut Source<'_>, attribute: &Attribute<'_>) {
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
                attribute.start,
                Target::RustPath {
                    path,
                    end: PathEnd::Name,
                    scope: scope(source, attribute.start),
                    brought: Vec::new(),
                    written_in: WrittenIn::Module,
                },
            ),
            Some((_, false)) => {}
            None => source.unsupported(
                attribute.start,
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
