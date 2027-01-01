use crate::structural_lint::source_parsers;
use anyhow::{Context, Result};
use std::path::Path;
use tree_sitter::{Node, Tree};

pub(super) struct ParsedText<'t> {
    pub text: &'t str,
    pub tree: Tree,
}

impl<'t> ParsedText<'t> {
    pub fn read(path: &Path, text: &'t str) -> Result<Self> {
        let tree = source_parsers::parse(path, text)?;
        let tree = tree.context("unsupported dependency language")?;
        Ok(Self { text, tree })
    }

    pub fn malformed(&self) -> Option<Node<'_>> {
        let root = self.tree.root_node();
        root.has_error().then(|| first_error(root))
    }
}

fn first_error(root: Node<'_>) -> Node<'_> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let invalid = node.is_error() || node.is_missing();
        if invalid {
            return node;
        }
        let mut cursor = node.walk();
        let children = Vec::from_iter(node.children(&mut cursor));
        pending.extend(children.into_iter().rev());
    }
    root
}
