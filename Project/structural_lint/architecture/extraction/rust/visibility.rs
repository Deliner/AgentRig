use super::conditions::decorations;
use super::path_syntax::{Attribute, compact};
use crate::structural_lint::architecture::extraction::references::{
    Access, PathVisibility, Source,
};
use crate::structural_lint::source_reading::{attributed, in_test_context, test_marker};
use grammar_names::{Syntax, field, node};
use std::mem::replace;
use tree_sitter::Node;

pub(super) fn inspect(source: &mut Source<'_>, modifier: Node<'_>) {
    let written = compact(source.text(modifier));
    let by_path = written.starts_with("pub(in");
    let tested = modifier
        .parent()
        .is_some_and(|item| test_code(source, item));
    let working = by_path && !tested;
    if working {
        source.output.path_visibilities.push(PathVisibility {
            written: source.text(modifier).to_owned(),
            line: modifier.start_position().row + 1,
        });
    }
}

pub(super) fn of_use(source: &mut Source<'_>, declaration: Node<'_>) {
    if let Some(modifier) = modifier(declaration) {
        inspect(source, modifier);
    }
}

pub(super) fn access(item: Node<'_>) -> Access {
    modifier(item).map_or(Access::Private, granted)
}

fn granted(modifier: Node<'_>) -> Access {
    let scope = modifier
        .named_children(&mut modifier.walk())
        .find(|child| !child.is_extra());
    match scope.map(|scope| scope.node_name()) {
        None => Access::Public,
        Some(node!(rust "self")) => Access::Private,
        Some(_) => Access::Limited,
    }
}

pub(super) fn constructor(item: Node<'_>) -> Access {
    let fields = item.field(field!(rust "body")).into_iter();
    let fields = fields.flat_map(|fields| {
        let mut parts = Vec::from_iter(fields.named_children(&mut fields.walk()));
        parts.retain(|part| !part.is_extra());
        parts
    });
    let mut access = access(item);
    let mut field = Access::Private;
    for part in fields {
        match part.node_name() {
            node!(rust "visibility_modifier") => field = granted(part),
            node!(rust "attribute_item") => {}
            _ => access = access.narrowed(replace(&mut field, Access::Private)),
        }
    }
    access
}

pub(super) fn of_macro(source: &Source<'_>, definition: Node<'_>) -> Access {
    let written = decorations(definition).filter_map(|node| Attribute::written(source, node));
    let mut applied = written.flat_map(|attribute| attribute.applied(source));
    let exported = applied.any(|attribute| attribute.path == "macro_export");
    match exported {
        true => Access::Public,
        false => Access::Private,
    }
}

pub(super) fn offered(source: &Source<'_>, item: Node<'_>) -> Option<usize> {
    let working = access(item).public() && !test_code(source, item);
    working.then(|| item.start_position().row + 1)
}

fn modifier(item: Node<'_>) -> Option<Node<'_>> {
    item.named_children(&mut item.walk())
        .find(|child| child.node_name() == node!(rust "visibility_modifier"))
}

pub(super) fn test_code(source: &Source<'_>, item: Node<'_>) -> bool {
    attributed(item, source.text, test_marker) || in_test_context(item, source.text)
}
