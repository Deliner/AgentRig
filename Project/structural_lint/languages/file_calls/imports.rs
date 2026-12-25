use crate::structural_lint::source_reading::{Code, last_segment, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub struct Item<'a> {
    pub module: &'a str,
    pub name: &'a str,
}

pub fn imports(node: Node<'_>, item: &Item<'_>, source: Code<'_>) -> bool {
    let mut root = node;
    while let Some(parent) = root.parent() {
        root = parent;
    }
    let mut pending = vec![(root, false)];
    while let Some((current, imported)) = pending.pop() {
        let inside = imported || current.node_name() == node!(rust "use_declaration");
        let named =
            current.node_name() == node!(rust "identifier") && text(current, source) == item.name;
        let found = inside && named && comes_from(current, item.module, source);
        if found {
            return true;
        }
        let mut cursor = current.walk();
        pending.extend(
            current
                .named_children(&mut cursor)
                .map(|child| (child, inside)),
        );
    }
    false
}

fn comes_from(name: Node<'_>, module: &str, source: Code<'_>) -> bool {
    let parent = name.parent();
    let prefix = parent.and_then(|parent| match parent.node_name() {
        node!(rust "scoped_identifier") => parent.field(field!(rust "path")),
        node!(rust "use_list") => parent
            .parent()
            .and_then(|list| list.field(field!(rust "path"))),
        _ => None,
    });
    prefix.is_some_and(|path| path != name && last_segment(path, source) == module)
}
