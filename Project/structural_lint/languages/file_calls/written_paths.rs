use super::imports::{Item, imports};
use crate::structural_lint::source_parsers;
use crate::structural_lint::source_reading::{Code, text};
use anyhow::{Context as _, Result};
use grammar_names::{Syntax, node};
use std::path::Path;
use tree_sitter::Node;

const PACKAGE: &str = "CARGO_MANIFEST_DIR";
const READS: [&str; 2] = ["read", "read_to_string"];

#[derive(Clone, Copy)]
pub enum Base {
    Source,
    Package,
}

pub struct WrittenPath {
    pub base: Base,
    pub text: String,
}

enum Token<'a> {
    Literal(&'a str),
    Escaped,
    Word(&'a str),
}

pub fn written_paths(path: &Path, source: &str) -> Result<Vec<WrittenPath>> {
    let tree = source_parsers::parse(path, source)?.context("unsupported source language")?;
    let root = tree.root_node();
    let code = Code::new(path, source);
    let tokens = tokens(root, code);
    let imported: Vec<&str> = READS
        .into_iter()
        .filter(|name| imports(root, &Item { module: "fs", name }, code))
        .collect();
    let starts = 0..tokens.len();
    let calls = starts.filter_map(|start| {
        let (before, rest) = tokens.split_at_checked(start)?;
        reader(rest).or_else(|| imported_reader(before.last(), rest, &imported))
    });
    Ok(calls
        .filter_map(|(base, rest)| written(base, &arguments(rest)))
        .collect())
}

fn tokens<'a>(root: Node<'_>, source: Code<'a>) -> Vec<Token<'a>> {
    let mut tokens = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        match node.node_name() {
            node!(rust "string_literal") | node!(rust "raw_string_literal") => {
                tokens.push(literal(node, source));
            }
            node!(rust "line_comment") | node!(rust "block_comment") => {}
            _ => {
                let mut cursor = node.walk();
                let children: Vec<_> = node.children(&mut cursor).collect();
                let leaf = children.is_empty();
                if leaf {
                    tokens.push(Token::Word(text(node, source)));
                }
                pending.extend(children.into_iter().rev());
            }
        }
    }
    tokens
}

fn literal<'a>(node: Node<'_>, source: Code<'a>) -> Token<'a> {
    let mut cursor = node.walk();
    let parts: Vec<_> = node.named_children(&mut cursor).collect();
    match parts.as_slice() {
        [] => Token::Literal(""),
        [content] if content.node_name() == node!(rust "string_content") => {
            Token::Literal(text(*content, source))
        }
        _ => Token::Escaped,
    }
}

fn reader<'t, 'a>(tokens: &'t [Token<'a>]) -> Option<(Base, &'t [Token<'a>])> {
    match tokens {
        [
            Token::Word("include" | "include_str" | "include_bytes"),
            Token::Word("!"),
            rest @ ..,
        ] => Some((Base::Source, rest)),
        [
            Token::Word("fs"),
            Token::Word("::"),
            Token::Word("read" | "read_to_string"),
            rest @ ..,
        ]
        | [
            Token::Word("File"),
            Token::Word("::"),
            Token::Word("open"),
            rest @ ..,
        ] => Some((Base::Package, rest)),
        _ => None,
    }
}

fn imported_reader<'t, 'a>(
    before: Option<&Token<'a>>,
    tokens: &'t [Token<'a>],
    imported: &[&str],
) -> Option<(Base, &'t [Token<'a>])> {
    let (name, rest) = tokens.split_first()?;
    let own = word(name).is_some_and(|name| imported.contains(&name));
    let called = rest.first().and_then(word) == Some("(");
    let qualified = before
        .and_then(word)
        .is_some_and(|before| ["::", ".", "fn"].contains(&before));
    (own && called && !qualified).then_some((Base::Package, rest))
}

fn word<'a>(token: &Token<'a>) -> Option<&'a str> {
    match token {
        Token::Word(word) => Some(word),
        Token::Literal(_) | Token::Escaped => None,
    }
}

fn arguments<'t, 'a>(tokens: &'t [Token<'a>]) -> Vec<&'t Token<'a>> {
    let mut depth = 0_usize;
    let mut found = Vec::new();
    for token in tokens {
        match token {
            Token::Word("(" | "[" | "{") => depth = depth.saturating_add(1),
            Token::Word(")" | "]" | "}") => depth = depth.saturating_sub(1),
            Token::Word("," | "&") => {}
            Token::Word(_) | Token::Literal(_) | Token::Escaped => found.push(token),
        }
        let closed = depth == 0;
        if closed {
            break;
        }
    }
    found
}

fn written(base: Base, arguments: &[&Token<'_>]) -> Option<WrittenPath> {
    match arguments {
        [Token::Literal(text)] => Some(WrittenPath {
            base,
            text: (*text).to_owned(),
        }),
        [
            Token::Word("concat"),
            Token::Word("!"),
            Token::Word("env"),
            Token::Word("!"),
            Token::Literal(PACKAGE),
            parts @ ..,
        ] => Some(WrittenPath {
            base: Base::Package,
            text: joined(parts)?.strip_prefix('/')?.to_owned(),
        }),
        [Token::Word("concat"), Token::Word("!"), parts @ ..] => Some(WrittenPath {
            base,
            text: joined(parts)?,
        }),
        _ => None,
    }
}

fn joined(parts: &[&Token<'_>]) -> Option<String> {
    parts
        .iter()
        .map(|part| match part {
            Token::Literal(text) => Some(*text),
            Token::Escaped | Token::Word(_) => None,
        })
        .collect()
}
