use super::parsing::{language, parse};
use anyhow::Result;
use grammar_names::{Syntax, node};
use std::path::Path;
use tree_sitter::Node;

struct Marker<'a> {
    id: &'a str,
    rule: Option<&'a str>,
}
pub struct Exception {
    pub line: usize,
    pub last_line: usize,
    pub decision: String,
    pub rule: String,
}

// DECISION: D037
pub fn reference(comment: &str) -> Option<&str> {
    marker(comment).map(|marker| marker.id)
}
pub fn holds_exceptions(path: &Path) -> bool {
    by_lines(path) || language(path).is_some()
}
pub fn exceptions(path: &Path, source: &str) -> Result<Vec<Exception>> {
    let lines = by_lines(path);
    if lines {
        return Ok(line_exceptions(source));
    }
    let unmarked = !source.lines().any(ends_in_exception);
    if unmarked {
        return Ok(Vec::new());
    }
    Ok(parse(path, source)?
        .map(|tree| tree_exceptions(tree.root_node(), source))
        .unwrap_or_default())
}
fn by_lines(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "yaml" || extension == "toml")
}
fn ends_in_exception(line: &str) -> bool {
    line.match_indices(['/', '#']).any(|(start, _)| {
        line.get(start..)
            .and_then(marker)
            .is_some_and(|marker| marker.rule.is_some())
    })
}
pub fn tree_exceptions(root: Node<'_>, source: &str) -> Vec<Exception> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let commented = comment(node);
        if commented {
            let text = source.get(node.byte_range()).unwrap_or_default();
            let exception = located(node.start_position().row + 1, text);
            found.extend(exception.map(|exception| Exception {
                last_line: last_line(node).unwrap_or(exception.last_line),
                ..exception
            }));
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    found.sort_by_key(|exception| exception.line);
    found
}
fn comment(node: Node<'_>) -> bool {
    matches!(
        node.node_name(),
        node!(rust "line_comment") | node!(python bash "comment")
    )
}
fn last_line(marker: Node<'_>) -> Option<usize> {
    let below = std::iter::successors(marker.next_named_sibling(), Node::next_named_sibling);
    let mut constructs = below.filter(|node| !comment(*node));
    let first = constructs.next()?;
    let row = first.start_position().row;
    let beside = constructs.take_while(|node| node.start_position().row == row);
    let last = beside.last().unwrap_or(first);
    Some(last.end_position().row + 1)
}
pub fn line_exceptions(source: &str) -> Vec<Exception> {
    source
        .lines()
        .enumerate()
        .filter_map(|(index, line)| located(index + 1, line.trim()))
        .collect()
}
fn located(line: usize, comment: &str) -> Option<Exception> {
    let marker = marker(comment)?;
    let rule = marker.rule?;
    Some(Exception {
        line,
        last_line: line + 1,
        decision: marker.id.to_owned(),
        rule: rule.to_owned(),
    })
}
fn marker(comment: &str) -> Option<Marker<'_>> {
    let body = comment.trim_end();
    let marked = body.strip_prefix("//").or_else(|| body.strip_prefix('#'))?;
    let (label, named) = marked.strip_prefix(' ')?.split_once(": ")?;
    let (id, rule) = match named.split_once(' ') {
        Some((id, rule)) => (id, Some(rule)),
        None => (named, None),
    };
    let prefix = match (label, rule) {
        ("DECISION", _) => "D",
        ("INVARIANT", None) => "I",
        _ => return None,
    };
    let digits = id.strip_prefix(prefix)?;
    let numbered = digits.len() >= 3 && digits.bytes().all(|byte| byte.is_ascii_digit());
    let single = rule.is_none_or(|rule| !rule.is_empty() && !rule.contains(char::is_whitespace));
    (numbered && single).then_some(Marker { id, rule })
}
