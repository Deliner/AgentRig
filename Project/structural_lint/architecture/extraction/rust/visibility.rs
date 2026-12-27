use super::path_syntax::compact;
use crate::structural_lint::architecture::extraction::references::{
    Access, PathVisibility, Source,
};
use crate::structural_lint::source_reading::{attributed, in_test_context, test_marker};
use grammar_names::{Syntax, field, node};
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

pub(super) fn access(source: &Source<'_>, item: Node<'_>) -> Access {
    granted(source, modifier(item))
}

fn granted(source: &Source<'_>, modifier: Option<Node<'_>>) -> Access {
    let written = modifier.map(|modifier| compact(source.text(modifier)));
    match written.as_deref() {
        None | Some("pub(self)") => Access::Private,
        Some("pub") => Access::Public,
        Some(_) => Access::Limited,
    }
}

pub(super) fn constructor(source: &Source<'_>, item: Node<'_>) -> Access {
    let fields = item.field(field!(rust "body")).into_iter();
    let fields = fields.flat_map(|fields| {
        let mut parts = Vec::from_iter(fields.named_children(&mut fields.walk()));
        parts.retain(|part| !part.is_extra());
        parts
    });
    let mut access = access(source, item);
    let mut modifier = None;
    for part in fields {
        match part.node_name() {
            node!(rust "visibility_modifier") => modifier = Some(part),
            node!(rust "attribute_item") => {}
            _ => access = access.narrowed(granted(source, modifier.take())),
        }
    }
    access
}

pub(super) fn offered(source: &Source<'_>, item: Node<'_>) -> Option<usize> {
    let working = access(source, item).public() && !test_code(source, item);
    working.then(|| item.start_position().row + 1)
}

fn modifier(item: Node<'_>) -> Option<Node<'_>> {
    item.named_children(&mut item.walk())
        .find(|child| child.node_name() == node!(rust "visibility_modifier"))
}

pub(super) fn test_code(source: &Source<'_>, item: Node<'_>) -> bool {
    attributed(item, source.text, test_marker) || in_test_context(item, source.text)
}
