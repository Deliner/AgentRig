use super::python;
use super::references::References;
use super::references::{Source, WrittenNames};
use super::rust;
use crate::structural_lint::{languages, source_reading};
use anyhow::{Context, Result};
use std::{collections::BTreeSet, path::Path};
use tree_sitter::Node;

pub fn extract(path: &Path, text: &str, sought: &BTreeSet<String>) -> Result<References> {
    let handler = languages::handler(path).context("unsupported dependency language")?;
    let tree = crate::structural_lint::source_parsers::parse(path, text)?
        .context("unsupported dependency language")?;
    let text = source_reading::Code::new(path, text);
    let mut source = Source {
        path,
        text,
        written: WrittenNames::default(),
        output: References::default(),
    };
    let malformed = tree.root_node().has_error();
    if malformed {
        source.unsupported(first_error(tree.root_node()), "malformed source syntax");
        return Ok(source.output);
    }
    let rust = handler.name == "rust";
    if rust {
        rust::read_names(&mut source, tree.root_node(), sought);
    }
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        let descend = match handler.name {
            "rust" => rust::inspect(&mut source, node),
            _ => python::inspect(&mut source, node),
        };
        if descend {
            let mut cursor = node.walk();
            pending.extend(
                node.named_children(&mut cursor)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev(),
            );
        }
    }
    let understood = rust && source.output.issues.is_empty();
    source.output.declares_only = understood && rust::declares_only(tree.root_node());
    Ok(source.output)
}

fn first_error(root: Node<'_>) -> Node<'_> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let invalid = node.is_error() || node.is_missing();
        if invalid {
            return node;
        }
        let mut cursor = node.walk();
        pending.extend(
            node.children(&mut cursor)
                .collect::<Vec<_>>()
                .into_iter()
                .rev(),
        );
    }
    root
}
