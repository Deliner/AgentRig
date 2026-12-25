use crate::structural_lint::source_reading::{Code, descendants, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub struct Item<'a> {
    pub module: &'a str,
    pub name: &'a str,
}

pub fn imports(node: Node<'_>, item: &Item<'_>, source: Code<'_>) -> bool {
    let mut inside = node;
    while let Some(scope) = inside.parent() {
        let found = uses(scope)
            .into_iter()
            .any(|line| brings(line, item, source));
        if found {
            return true;
        }
        let closed = scope.node_name() == node!(rust "mod_item")
            && !uses(inside)
                .into_iter()
                .any(|line| passes_down(line, item.name, source));
        if closed {
            return false;
        }
        inside = scope;
    }
    false
}

fn uses(scope: Node<'_>) -> Vec<Node<'_>> {
    values(scope)
        .into_iter()
        .filter(|item| item.node_name() == node!(rust "use_declaration"))
        .collect()
}

fn brings(line: Node<'_>, item: &Item<'_>, source: Code<'_>) -> bool {
    descendants(line).into_iter().any(|part| {
        part.node_name() == node!(rust "identifier")
            && text(part, source) == item.name
            && comes_from(part, item.module, source)
    })
}

fn passes_down(line: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let above = text(line, source).contains("super::");
    let named = descendants(line).into_iter().any(|part| {
        let itself = part.node_name() == node!(rust "identifier") && text(part, source) == name;
        itself || part.node_name() == node!(rust "use_wildcard")
    });
    above && named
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
