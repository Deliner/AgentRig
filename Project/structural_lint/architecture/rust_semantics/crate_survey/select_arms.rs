use super::build_conditions::predicate;
use crate::structural_lint::architecture::rust_semantics::{
    meaning::EDITION, syntax_reading::spaced,
};
use cfg::CfgExpr;
use syntax::{AstNode, NodeOrToken, SyntaxElement, SyntaxKind, SyntaxNode, ast};

const ANY_BUILD: &str = "_";
const UNREAD: [SyntaxKind; 2] = [SyntaxKind::R_CURLY, SyntaxKind::COMMENT];
const ARROW: [SyntaxKind; 2] = [SyntaxKind::FAT_ARROW, SyntaxKind::R_ANGLE];

pub(super) fn select_arms(tokens: &SyntaxNode) -> Vec<CfgExpr> {
    let parts = tokens.children_with_tokens().skip(1);
    let parts = Vec::from_iter(parts.filter(|part| !UNREAD.contains(&part.kind())));
    let mut rest = parts.as_slice();
    let mut arms = Vec::new();
    while let Some(arrow) = rest.iter().position(|part| ARROW.contains(&part.kind())) {
        let (condition, body) = rest.split_at(arrow);
        arms.push(condition_in(&spaced(condition)));
        rest = behind_the_body(body.get(1..).unwrap_or_default());
    }
    arms
}

fn behind_the_body(rest: &[SyntaxElement]) -> &[SyntaxElement] {
    let start = rest.iter().position(|part| !part.kind().is_trivia());
    let first = start.and_then(|start| rest.get(start));
    let block = match first {
        Some(NodeOrToken::Node(group)) => group.text().char_at(0.into()) == Some('{'),
        Some(NodeOrToken::Token(_)) | None => false,
    };
    let end = match block {
        true => start,
        false => comma_behind_an_expression(rest).or_else(|| last_block_of_an_expression(rest)),
    };
    end.and_then(|end| rest.get(end + 1..)).unwrap_or_default()
}

fn comma_behind_an_expression(rest: &[SyntaxElement]) -> Option<usize> {
    let mut commas = places(rest, SyntaxKind::COMMA);
    commas.find(|end| is_an_expression(&rest[..*end]))
}

fn last_block_of_an_expression(rest: &[SyntaxElement]) -> Option<usize> {
    let mut groups = places(rest, SyntaxKind::TOKEN_TREE).rev();
    groups.find(|end| is_an_expression(&rest[..=*end]))
}

fn places(rest: &[SyntaxElement], kind: SyntaxKind) -> impl DoubleEndedIterator<Item = usize> + '_ {
    let parts = rest.iter().enumerate();
    parts
        .filter(move |(_, part)| part.kind() == kind)
        .map(|(place, _)| place)
}

fn is_an_expression(parts: &[SyntaxElement]) -> bool {
    let read = ast::Expr::parse(&spaced(parts), EDITION);
    let is_whole = ast::Expr::can_cast(read.syntax_node().kind());
    is_whole && read.errors().is_empty()
}

fn condition_in(written: &str) -> CfgExpr {
    let written = written.trim().trim_end_matches('=');
    let written = written.trim_start_matches(',').trim();
    match written {
        ANY_BUILD => CfgExpr::All(Box::new([])),
        _ => predicate(written),
    }
}
