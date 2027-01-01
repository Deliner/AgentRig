use super::{
    parsed_text::ParsedText,
    python,
    references::{References, Source},
};
use crate::structural_lint::source_reading::Code;
use anyhow::Result;
use std::path::Path;

pub fn extract(path: &Path, text: &str) -> Result<References> {
    let parsed = ParsedText::read(path, text)?;
    let mut source = Source {
        path,
        text: Code::new(path, text),
        output: References::default(),
    };
    if let Some(error) = parsed.malformed() {
        source.unsupported(error, "malformed source syntax");
        return Ok(source.output);
    }
    let mut pending = vec![parsed.tree.root_node()];
    while let Some(node) = pending.pop() {
        let descend = python::inspect(&mut source, node);
        if descend {
            let mut cursor = node.walk();
            let children = Vec::from_iter(node.named_children(&mut cursor));
            pending.extend(children.into_iter().rev());
        }
    }
    Ok(source.output)
}
