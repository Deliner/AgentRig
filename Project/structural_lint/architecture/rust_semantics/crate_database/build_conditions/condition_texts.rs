use crate::structural_lint::architecture::rust_semantics::meaning::EDITION;
use cfg::CfgExpr;
use std::iter::successors;
use syntax::{AstNode, NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, ast};

const NAMES: [&str; 2] = ["cfg", "cfg_attr"];

pub(super) fn predicates(tokens: &SyntaxNode) -> Vec<CfgExpr> {
    let tokens = tokens.descendants_with_tokens();
    let tokens = tokens.filter_map(NodeOrToken::into_token);
    let named = tokens.filter(|token| NAMES.contains(&token.text()));
    named.filter_map(|name| predicate(&name)).collect()
}

fn predicate(name: &SyntaxToken) -> Option<CfgExpr> {
    let after = successors(name.next_sibling_or_token(), |part| {
        part.next_sibling_or_token()
    });
    let group = after
        .filter(|part| !part.kind().is_trivia())
        .find(|part| part.kind() != SyntaxKind::BANG)?;
    let written = format!("#[cfg{}] fn f() {{}}", group.into_node()?.text());
    let file = SourceFile::parse(&written, EDITION).tree();
    let mut nodes = file.syntax().descendants();
    nodes
        .find_map(ast::CfgPredicate::cast)
        .map(CfgExpr::parse_from_ast)
}
