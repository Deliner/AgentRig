use std::path::Path;
use tree_sitter::Node;

#[derive(Clone, Copy)]
pub struct Code<'a> {
    path: &'a Path,
    text: &'a str,
}
impl<'a> Code<'a> {
    pub fn new(path: &'a Path, text: &'a str) -> Self {
        Self { path, text }
    }
    pub fn path(self) -> &'a Path {
        self.path
    }
    pub fn as_str(self) -> &'a str {
        self.text
    }
}
// DECISION: D127 allow-justification
#[expect(clippy::string_slice)]
pub fn text<'a>(node: Node<'_>, source: Code<'a>) -> &'a str {
    &source.text[node.byte_range()]
}
pub fn descendants(node: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        let mut cursor = current.walk();
        pending.extend(current.named_children(&mut cursor));
        found.push(current);
    }
    found
}
pub fn values(list: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = list.walk();
    list.named_children(&mut cursor)
        .filter(|child| !child.is_extra())
        .collect()
}
pub fn sole(list: Node<'_>) -> Option<Node<'_>> {
    match values(list).as_slice() {
        [single] => Some(*single),
        _ => None,
    }
}
