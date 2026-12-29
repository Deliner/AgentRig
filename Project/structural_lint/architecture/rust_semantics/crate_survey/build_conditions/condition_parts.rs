use cfg::{CfgAtom, CfgExpr};
use syntax::{AstNode, SyntaxNode, ast};

pub fn opposite(condition: CfgExpr) -> CfgExpr {
    CfgExpr::Not(Box::new(condition))
}

pub fn is_understood(written: &SyntaxNode, condition: &CfgExpr) -> bool {
    let atoms = written.children().filter_map(ast::CfgPredicate::cast);
    let atoms = atoms.flat_map(|condition| condition.syntax().descendants());
    let mut atoms = atoms.filter_map(ast::CfgAtom::cast);
    is_whole(condition)
        && atoms.all(|atom| atom.eq_token().is_none() || atom.string_token().is_some())
}

fn is_whole(condition: &CfgExpr) -> bool {
    match condition {
        CfgExpr::Invalid => false,
        CfgExpr::Atom(_) => true,
        CfgExpr::All(parts) | CfgExpr::Any(parts) => parts.iter().all(is_whole),
        CfgExpr::Not(inner) => is_whole(inner),
    }
}

pub(super) fn atoms(condition: &CfgExpr) -> Vec<CfgAtom> {
    let mut waiting = vec![condition];
    let mut atoms = Vec::new();
    while let Some(part) = waiting.pop() {
        match part {
            CfgExpr::Invalid => {}
            CfgExpr::Atom(atom) => atoms.push(atom.clone()),
            CfgExpr::All(parts) | CfgExpr::Any(parts) => waiting.extend(parts),
            CfgExpr::Not(inner) => waiting.push(inner),
        }
    }
    atoms
}
