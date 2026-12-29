use super::build_conditions::predicate;
use cfg::CfgExpr;
use syntax::{NodeOrToken, SyntaxKind, SyntaxNode};

const ANY_BUILD: &str = "_";
const ARROW: [SyntaxKind; 2] = [SyntaxKind::FAT_ARROW, SyntaxKind::R_ANGLE];

pub(super) fn select_arms(tokens: &SyntaxNode) -> Vec<CfgExpr> {
    let parts = tokens.children_with_tokens();
    let mut parts = parts.filter(|part| !part.kind().is_trivia()).skip(1);
    let mut arms = Vec::new();
    let mut written = String::new();
    while let Some(part) = parts.next() {
        let in_the_condition = !ARROW.contains(&part.kind());
        if in_the_condition {
            written.push_str(&format!(" {part}"));
            continue;
        }
        arms.push(condition(written.trim_end_matches('=').trim()));
        written.clear();
        let body = parts.next();
        let ends_with_a_comma = body.is_none_or(|body| match body {
            NodeOrToken::Node(group) => group.text().char_at(0.into()) != Some('{'),
            NodeOrToken::Token(_) => true,
        });
        if ends_with_a_comma {
            parts.find(|part| part.kind() == SyntaxKind::COMMA);
        }
    }
    arms
}

fn condition(written: &str) -> CfgExpr {
    let written = written.trim_start_matches(',').trim();
    match written {
        ANY_BUILD => CfgExpr::All(Box::new([])),
        _ => predicate(written),
    }
}
