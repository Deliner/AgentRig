use super::build_conditions::predicate;
use crate::structural_lint::architecture::rust_semantics::{
    meaning::EDITION, syntax_reading::spaced,
};
use cfg::CfgExpr;
use syntax::{NodeOrToken, SyntaxElement, SyntaxKind, SyntaxNode, ast};

const ANY_BUILD: &str = "_";
const ARROW: [SyntaxKind; 2] = [SyntaxKind::FAT_ARROW, SyntaxKind::R_ANGLE];

pub(super) fn select_arms(tokens: &SyntaxNode) -> Vec<CfgExpr> {
    let parts = tokens.children_with_tokens().skip(1);
    let parts = Vec::from_iter(parts.filter(|part| part.kind() != SyntaxKind::R_CURLY));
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
    let ends = rest.iter().enumerate();
    let mut commas = ends.filter(|(_, part)| part.kind() == SyntaxKind::COMMA);
    let end = match block {
        true => start,
        false => commas
            .find(|(end, _)| is_an_expression(&rest[..*end]))
            .map(|(end, _)| end),
    };
    end.and_then(|end| rest.get(end + 1..)).unwrap_or_default()
}

fn is_an_expression(parts: &[SyntaxElement]) -> bool {
    let read = ast::Expr::parse(&spaced(parts), EDITION);
    read.errors().is_empty()
}

fn condition_in(written: &str) -> CfgExpr {
    let written = written.trim().trim_end_matches('=');
    let written = written.trim_start_matches(',').trim();
    match written {
        ANY_BUILD => CfgExpr::All(Box::new([])),
        _ => predicate(written),
    }
}
