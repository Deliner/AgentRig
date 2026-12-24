use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Structure};
use crate::structural_lint::source_parsers;
use crate::structural_lint::source_reading::{
    Code, attribute_path, attributed, descendants, last_segment, text,
};
use anyhow::{Context as _, Result};
use grammar_names::{Syntax, field, node};
use std::path::Path;
use tree_sitter::Node;

const TEST_ATTRIBUTES: [&str; 2] = ["test", "rstest"];
const PROPERTY_TESTS: &str = "proptest";

pub(super) fn rust(name: &str) -> bool {
    name == "tests.rs"
}
pub fn python(name: &str) -> bool {
    name.strip_suffix(".py")
        .is_some_and(|stem| stem.starts_with("test_") || stem.ends_with("_test"))
}
pub fn rust_tests(path: &Path, source: &str) -> Result<Vec<String>> {
    let tree = source_parsers::parse(path, source)?.context("unsupported source language")?;
    let code = Code::new(path, source);
    let mut tests = Vec::new();
    for node in descendants(tree.root_node()) {
        let name = match node.node_name() {
            node!(rust "function_item") => test_function(node, code),
            node!(rust "token_tree") => property_test(node, code),
            _ => None,
        };
        tests.extend(name.map(|name| path_in_file(name, code)));
    }
    Ok(tests)
}
fn test_function<'a>(function: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let name = function.field(field!(rust "name"))?;
    attributed(function, source, test_attribute).then_some(name)
}
fn test_attribute(node: Node<'_>, source: Code<'_>) -> bool {
    attribute_path(node).is_some_and(|path| TEST_ATTRIBUTES.contains(&last_segment(path, source)))
}
fn property_test<'a>(attribute: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let called = attribute
        .parent()?
        .parent()?
        .field(field!(rust "macro"))
        .is_some_and(|name| last_segment(name, source) == PROPERTY_TESTS);
    let marked = called && text(attribute, source) == "[test]";
    let mut following = marked.then(|| attribute.next_named_sibling()).flatten();
    while let Some(node) = following {
        let name = node.node_name() == node!(rust "identifier");
        if name {
            return Some(node);
        }
        following = node.next_named_sibling();
    }
    None
}
fn path_in_file(name: Node<'_>, source: Code<'_>) -> String {
    let mut names = vec![text(name, source)];
    let mut enclosing = name.parent();
    while let Some(node) = enclosing {
        let module = node.node_name() == node!(rust "mod_item");
        if module {
            let name = node.field(field!(rust "name"));
            names.extend(name.map(|name| text(name, source)));
        }
        enclosing = node.parent();
    }
    names.reverse();
    names.join("::")
}
pub(super) fn misplaced(path: &Path, test_file: Option<fn(&str) -> bool>) -> Vec<Measurement> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let placed = path.components().any(|part| part.as_os_str() == "tests");
    let outside = test_file.is_some_and(|test_file| test_file(name)) && !placed;
    let measurement = outside.then(|| Measurement {
        kind: Kind::Structure(Structure::TestPlacement),
        line: 1,
        symbol: name.into(),
        actual: 1,
    });
    measurement.into_iter().collect()
}
