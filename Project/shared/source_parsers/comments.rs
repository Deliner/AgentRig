use super::parsing::parse;
use anyhow::Result;
use grammar_names::{Syntax, node};
use std::path::Path;

pub struct Comment<'a> {
    pub line: usize,
    pub text: &'a str,
}

pub fn comments<'a>(path: &Path, source: &'a str) -> Result<Vec<Comment<'a>>> {
    let by_lines = hash_lines(path);
    if by_lines {
        return Ok(source
            .lines()
            .enumerate()
            .map(|(index, line)| Comment {
                line: index + 1,
                text: line.trim(),
            })
            .filter(|comment| comment.text.starts_with('#'))
            .collect());
    }
    let Some(tree) = parse(grammar_path(path, source), source)? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        let comment = matches!(
            node.node_name(),
            node!(rust "line_comment") | node!(python bash "comment")
        );
        if comment {
            found.push(Comment {
                line: node.start_position().row + 1,
                text: source.get(node.byte_range()).unwrap_or_default().trim(),
            });
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    Ok(found)
}

pub(super) fn hash_lines(path: &Path) -> bool {
    let configured = path.extension().is_some_and(|extension| {
        ["yaml", "yml", "toml", "just"]
            .iter()
            .any(|kind| extension == *kind)
    });
    configured || path.file_name().is_some_and(|name| name == "justfile")
}

pub fn grammar_path<'a>(path: &'a Path, source: &str) -> &'a Path {
    let shebang = source.lines().next().unwrap_or_default();
    let shell = path.extension().is_none() && shebang.starts_with("#!") && shebang.contains("sh");
    if shell { Path::new("source.sh") } else { path }
}
