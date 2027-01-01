use super::{facts::PathVisibility, test_code};
use crate::structural_lint::source_reading::{self, Code};
use tree_sitter::Node;

pub(super) fn by_path(modifier: Node<'_>, text: Code<'_>) -> Option<PathVisibility> {
    let written = source_reading::text(modifier, text);
    let by_path = written
        .split_whitespace()
        .collect::<String>()
        .starts_with("pub(in");
    let tested = modifier
        .parent()
        .is_some_and(|item| test_code::within(item, text));
    let working = by_path && !tested;
    working.then(|| PathVisibility {
        written: written.to_owned(),
        line: modifier.start_position().row + 1,
    })
}
