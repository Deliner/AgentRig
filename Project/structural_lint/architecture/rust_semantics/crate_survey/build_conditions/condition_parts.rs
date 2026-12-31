use cfg::{CfgAtom, CfgExpr, CfgOptions};
use std::{
    cmp::{self, Ordering},
    hash,
    sync::Arc,
};
use syntax::{AstNode, SyntaxNode, ast};

#[derive(Clone, Copy)]
enum Origin {
    Written,
    OtherDefinitionsOff,
}

struct Read {
    origin: Origin,
    text: String,
    expression: CfgExpr,
    atoms: Vec<CfgAtom>,
}

#[derive(Clone)]
pub struct Condition(Arc<Read>);

impl Condition {
    pub fn read(expression: CfgExpr) -> Self {
        Self::of(Origin::Written, expression)
    }

    fn of(origin: Origin, expression: CfgExpr) -> Self {
        Self(Arc::new(Read {
            origin,
            text: expression.to_string(),
            atoms: atoms(&expression),
            expression,
        }))
    }

    pub fn opposite(&self) -> Self {
        Self::read(CfgExpr::Not(Box::new(self.0.expression.clone())))
    }

    pub fn holds_in(&self, build: &CfgOptions) -> bool {
        build.check(&self.0.expression) != Some(false)
    }

    fn is_written(&self) -> bool {
        match self.0.origin {
            Origin::Written => true,
            Origin::OtherDefinitionsOff => false,
        }
    }

    pub(super) fn expression(&self) -> &CfgExpr {
        &self.0.expression
    }

    pub(super) fn atoms(&self) -> &[CfgAtom] {
        &self.0.atoms
    }
}

impl PartialEq for Condition {
    fn eq(&self, other: &Self) -> bool {
        let (Self(own), Self(other)) = (self, other);
        Arc::ptr_eq(own, other) || own.text == other.text
    }
}

impl Eq for Condition {}

impl PartialOrd for Condition {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(cmp::Ord::cmp(self, other))
    }
}

impl Ord for Condition {
    fn cmp(&self, other: &Self) -> Ordering {
        let (Self(own), Self(other)) = (self, other);
        own.text.cmp(&other.text)
    }
}

impl hash::Hash for Condition {
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        let Self(own) = self;
        own.text.hash(state);
    }
}

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Given(Vec<Condition>);

impl Given {
    pub fn with(&self, own: &Condition) -> Self {
        let others = self.0.iter().filter(|one| *one != own);
        Self(others.chain([own]).cloned().collect())
    }

    pub fn and(&self, other: &Self) -> Self {
        let own = self.0.iter().filter(|one| !other.0.contains(one));
        Self(own.chain(&other.0).cloned().collect())
    }

    pub fn as_written(&self) -> Self {
        let written = self.0.iter().filter(|one| one.is_written());
        Self(written.cloned().collect())
    }

    pub(super) fn holds_in(&self, build: &CfgOptions) -> bool {
        self.0.iter().all(|one| one.holds_in(build))
    }

    pub(super) fn all(conditions: impl Iterator<Item = Condition>) -> Self {
        Self(conditions.collect())
    }

    pub(super) fn conditions(&self) -> &[Condition] {
        &self.0
    }

    pub(super) fn opposite(&self) -> Condition {
        let parts = self.0.iter().map(|part| part.expression().clone());
        let all_hold = CfgExpr::All(parts.collect());
        Condition::of(
            Origin::OtherDefinitionsOff,
            CfgExpr::Not(Box::new(all_hold)),
        )
    }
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
