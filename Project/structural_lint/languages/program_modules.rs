use crate::structural_lint::source_parsers;
use crate::structural_lint::source_reading::{Code, text};
use anyhow::{Context as _, Result};
use grammar_names::{Syntax, field, node};
use std::path::Path;

pub struct Declared {
    pub line: usize,
    pub name: String,
}

pub fn declared_modules(path: &Path, source: &str) -> Result<Vec<Declared>> {
    let tree = source_parsers::parse(path, source)?.context("unsupported source language")?;
    let code = Code::new(path, source);
    let root = tree.root_node();
    let mut cursor = root.walk();
    let modules = root
        .named_children(&mut cursor)
        .filter(|item| item.node_name() == node!(rust "mod_item"));
    let declared = modules.filter_map(|item| {
        let name = item.field(field!(rust "name"))?;
        Some(Declared {
            line: item.start_position().row + 1,
            name: text(name, code).to_owned(),
        })
    });
    Ok(declared.collect())
}
