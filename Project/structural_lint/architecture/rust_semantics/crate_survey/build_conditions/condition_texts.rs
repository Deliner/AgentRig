use super::condition_parts::atoms;
use crate::structural_lint::architecture::rust_semantics::meaning::EDITION;
use cfg::{CfgAtom, CfgExpr};
use std::iter::successors;
use syntax::{AstNode, NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, ast};

const NAMES: [&str; 2] = ["cfg", "cfg_attr"];

pub(super) fn mentioned(text: &str) -> Vec<CfgAtom> {
    let unconditional = !NAMES.iter().any(|name| text.contains(name));
    if unconditional {
        return Vec::new();
    }
    let file = SourceFile::parse(text, EDITION).tree();
    let written = predicates(file.syntax());
    let in_tokens = file.syntax().descendants_with_tokens();
    let in_tokens = in_tokens.filter_map(NodeOrToken::into_token);
    let named = in_tokens.filter(|token| NAMES.contains(&token.text()));
    let named = named.filter_map(|name| in_the_group_after(&name));
    let all = Vec::from_iter(written.into_iter().chain(named));
    all.iter().flat_map(atoms).collect()
}

pub fn predicate(text: &str) -> CfgExpr {
    let file = SourceFile::parse(&format!("#[cfg({text})] fn f() {{}}"), EDITION).tree();
    let first = predicates(file.syntax()).into_iter().next();
    first.unwrap_or(CfgExpr::Invalid)
}

fn predicates(tree: &SyntaxNode) -> Vec<CfgExpr> {
    let nodes = tree.descendants().filter_map(ast::CfgPredicate::cast);
    nodes.map(CfgExpr::parse_from_ast).collect()
}

fn in_the_group_after(name: &SyntaxToken) -> Option<CfgExpr> {
    let mut after = successors(name.next_sibling_or_token(), |part| {
        part.next_sibling_or_token()
    });
    let group = after.find(|part| !part.kind().is_trivia() && part.kind() != SyntaxKind::BANG)?;
    let text = group.into_node()?.text().to_string();
    let inside = text.get(1..text.len().checked_sub(1)?)?;
    Some(predicate(inside))
}
