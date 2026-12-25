use super::path_syntax::compact;
use crate::structural_lint::architecture::extraction::references::{
    PathVisibility, Source, Visibility,
};
use crate::structural_lint::source_reading::{attributed, in_test_context, test_marker};
use grammar_names::{Syntax, node};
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

pub(super) fn of(source: &Source<'_>, item: Node<'_>) -> Visibility {
    let written = modifier(item).map(|modifier| compact(source.text(modifier)));
    match written.as_deref() {
        None => Visibility::Private,
        Some("pub") => Visibility::Public,
        Some(_) => Visibility::Restricted,
    }
}

pub(super) fn offered(source: &Source<'_>, item: Node<'_>) -> Option<usize> {
    let working = of(source, item).public() && !test_code(source, item);
    working.then(|| item.start_position().row + 1)
}

fn modifier(item: Node<'_>) -> Option<Node<'_>> {
    item.named_children(&mut item.walk())
        .find(|child| child.node_name() == node!(rust "visibility_modifier"))
}

fn test_code(source: &Source<'_>, item: Node<'_>) -> bool {
    attributed(item, source.text, test_marker) || in_test_context(item, source.text)
}
