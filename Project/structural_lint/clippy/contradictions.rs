// DECISION: D298
use crate::structural_lint::source_parsers;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result};
use grammar_names::{Syntax, node};
use std::ops::Range;
use std::path::PathBuf;
use tree_sitter::Node;

const ENTRY: &str = "mod.rs";

pub(super) struct Place {
    pub file: PathBuf,
    pub bytes: Range<usize>,
}

impl Place {
    pub fn contradicts(&self, rule: &str) -> Result<bool> {
        match rule {
            "clippy::redundant_pub_crate" => {
                let source = fs::read_to_string(&self.file)?;
                Ok(self.text(&source)?.starts_with("pub(super)"))
            }
            "unused_imports" => self.opens_a_type(),
            _ => Ok(false),
        }
    }

    fn text<'s>(&self, source: &'s str) -> Result<&'s str> {
        source
            .get(self.bytes.clone())
            .with_context(|| format!("a compiler message lies outside {}", self.file.display()))
    }

    fn opens_a_type(&self) -> Result<bool> {
        let elsewhere = self.file.file_name().is_none_or(|name| name != ENTRY);
        if elsewhere {
            return Ok(false);
        }
        let source = fs::read_to_string(&self.file)?;
        let named = type_name(self.text(&source)?);
        let tree = source_parsers::parse(&self.file, &source)?.context("no grammar for Rust")?;
        let root = tree.root_node();
        let import = root
            .descendant_for_byte_range(self.bytes.start, self.bytes.end)
            .and_then(declaration);
        Ok(named && import.is_some_and(|import| public(import, &source)))
    }
}

fn type_name(import: &str) -> bool {
    let path = import.split(" as ").next().unwrap_or_default();
    let name = path.rsplit("::").next().unwrap_or_default().trim();
    name.starts_with(char::is_uppercase) && name.contains(char::is_lowercase)
}

fn declaration(name: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(Some(name), Node::parent)
        .find(|node| node.node_name() == node!(rust "use_declaration"))
}

fn public(import: Node<'_>, source: &str) -> bool {
    let mut cursor = import.walk();
    let mut modifiers = import
        .named_children(&mut cursor)
        .filter(|child| child.node_name() == node!(rust "visibility_modifier"));
    modifiers.any(|modifier| source.get(modifier.byte_range()) == Some("pub"))
}
