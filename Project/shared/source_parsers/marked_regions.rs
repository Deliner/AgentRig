// DECISION: D281
use super::comments::{comments, grammar_path};
use super::decision_markers::reference;
use super::parsing::parse;
use anyhow::Result;
use grammar_names::{NodeName, Syntax, field, node};
use std::path::Path;
use tree_sitter::Node;

const DEFINITIONS: [NodeName; 15] = [
    node!(rust "function_item"),
    node!(rust "function_signature_item"),
    node!(rust "struct_item"),
    node!(rust "enum_item"),
    node!(rust "union_item"),
    node!(rust "trait_item"),
    node!(rust "impl_item"),
    node!(rust "type_item"),
    node!(rust "const_item"),
    node!(rust "static_item"),
    node!(rust "macro_definition"),
    node!(rust "mod_item"),
    node!(python bash "function_definition"),
    node!(python "class_definition"),
    node!(python "decorated_definition"),
];

pub struct Region<'a> {
    pub id: &'a str,
    pub text: &'a str,
}

pub fn marked_regions<'a>(path: &Path, source: &'a str) -> Result<Vec<Region<'a>>> {
    let Some(tree) = parse(grammar_path(path, source), source)? else {
        let marks = comments(path, source)?;
        let ids = marks.iter().filter_map(|comment| reference(comment.text));
        return Ok(ids.map(|id| Region { id, text: source }).collect());
    };
    let mut found = Vec::new();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        let comment = comment(node);
        let marked = comment
            .then(|| source.get(node.byte_range()))
            .flatten()
            .and_then(|text| reference(text.trim()));
        found.extend(marked.map(|id| Region {
            id,
            text: covered(node, source),
        }));
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    Ok(found)
}

fn comment(node: Node<'_>) -> bool {
    matches!(
        node.node_name(),
        node!(rust "line_comment") | node!(python bash "comment")
    )
}

fn covered<'a>(marker: Node<'_>, source: &'a str) -> &'a str {
    let below = following(marker).map(|node| marker.start_byte()..node.end_byte());
    let around = || {
        let mut ancestors = std::iter::successors(marker.parent(), Node::parent);
        ancestors
            .find(|node| definition(*node))
            .map(|node| node.byte_range())
    };
    below
        .or_else(around)
        .and_then(|range| source.get(range))
        .unwrap_or(source)
}

fn following(marker: Node<'_>) -> Option<Node<'_>> {
    let mut node = marker;
    loop {
        let next = node.next_named_sibling()?;
        let detached = next.start_position().row > node.end_position().row + 1;
        if detached {
            return None;
        }
        let between = comment(next) || next.node_name() == node!(rust "attribute_item");
        if between {
            node = next;
            continue;
        }
        let body = next.node_name() == node!(python "block");
        let item = if body { next.named_child(0)? } else { next };
        return definition(item).then_some(item);
    }
}

fn definition(node: Node<'_>) -> bool {
    let name = node.node_name();
    let declared_only = name == node!(rust "mod_item") && node.field(field!(rust "body")).is_none();
    DEFINITIONS.contains(&name) && !declared_only
}
