use crate::structural_lint::source_reading::{Code, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const TESTS: &str = "tests";

pub(super) struct ModuleLocation<'a> {
    name: &'a str,
    path: Option<&'a str>,
    enclosing: Vec<&'a str>,
}

impl<'a> ModuleLocation<'a> {
    pub(super) fn of(module: Node<'_>, source: Code<'a>) -> Option<Self> {
        let name = module.field(field!(rust "name"))?;
        Some(Self {
            name: text(name, source),
            path: declared_path(module, source),
            enclosing: std::iter::successors(module.parent(), Node::parent)
                .filter(|parent| parent.node_name() == node!(rust "mod_item"))
                .filter_map(|parent| parent.field(field!(rust "name")))
                .map(|name| text(name, source))
                .collect(),
        })
    }
    pub(super) fn symbol(&self) -> &'a str {
        self.path.unwrap_or(self.name)
    }
    pub(super) fn names_tests(&self) -> bool {
        self.enclosing.contains(&TESTS) || self.symbol().split('/').any(|part| part == TESTS)
    }
}
fn declared_path<'a>(module: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    std::iter::successors(module.prev_named_sibling(), Node::prev_named_sibling)
        .take_while(|item| item.is_extra() || item.node_name() == node!(rust "attribute_item"))
        .filter_map(|item| item.named_child(0))
        .filter(|attribute| attribute.node_name() == node!(rust "attribute"))
        .find(|attribute| {
            attribute
                .named_child(0)
                .is_some_and(|path| text(path, source) == "path")
        })
        .and_then(|attribute| attribute.field(field!(rust "value")))
        .and_then(|value| value.named_child(0))
        .map(|content| text(content, source))
}
