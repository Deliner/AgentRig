use crate::structural_lint::architecture::extraction::references::{Position, Sign, Signs, Source};
use crate::structural_lint::architecture::extraction::rust::syntax::compact;
use grammar_names::{Syntax, node};
use tree_sitter::Node;

#[derive(Clone, Copy)]
enum Piece<'t> {
    Token(Node<'t>),
    Opened(Node<'t>),
    Closed(Node<'t>),
}

#[derive(Clone, Copy)]
enum Side {
    Start,
    End,
}

// DECISION: D105
pub(super) struct Pieces<'t> {
    list: Vec<Piece<'t>>,
    depth: usize,
}

impl<'t> Pieces<'t> {
    pub(super) fn of(group: Node<'t>, depth: usize) -> Self {
        let mut pending = tokens(group);
        pending.reverse();
        let mut pending = Vec::from_iter(pending.into_iter().map(Piece::Token));
        let mut list = Vec::new();
        while let Some(piece) = pending.pop() {
            match piece {
                Piece::Token(token) if repeated(token) => {
                    let mut content = repetition(token);
                    content.reverse();
                    pending.push(Piece::Closed(token));
                    pending.extend(content.into_iter().map(Piece::Token));
                    list.push(Piece::Opened(token));
                }
                Piece::Token(_) | Piece::Opened(_) | Piece::Closed(_) => list.push(piece),
            }
        }
        Self { list, depth }
    }

    pub(super) fn len(&self) -> usize {
        self.list.len()
    }

    pub(super) fn depth(&self) -> usize {
        self.depth
    }

    pub(super) fn token(&self, index: usize) -> Option<Node<'t>> {
        match self.list.get(index)? {
            Piece::Token(token) => Some(*token),
            Piece::Opened(_) | Piece::Closed(_) => None,
        }
    }

    pub(super) fn position(&self, source: &Source<'_>, index: usize) -> Position {
        let (earlier, later) = self.list.split_at(index);
        let before = earlier.iter().rev().copied();
        let after = later.iter().skip(1).copied();
        Position {
            before: self.signs(source, before, Side::End),
            after: self.signs(source, after, Side::Start),
            depth: self.depth,
        }
    }

    fn signs(
        &self,
        source: &Source<'_>,
        pieces: impl Iterator<Item = Piece<'t>>,
        side: Side,
    ) -> Signs {
        let mut pieces = pieces.peekable();
        let mut signs = Vec::new();
        while let Some(piece) = pieces.next() {
            let last = pieces.peek().is_none();
            match (piece, side) {
                (Piece::Token(_), _) if last && self.depth == 0 => {
                    signs.push(Sign::Edge);
                    break;
                }
                (Piece::Token(token), _) => {
                    signs.push(sign(source, token, side));
                    break;
                }
                (Piece::Opened(group), Side::End) | (Piece::Closed(group), Side::Start) => {
                    signs.push(separator(source, group));
                }
                (Piece::Closed(_), Side::End) | (Piece::Opened(_), Side::Start) => {
                    signs.push(Sign::Anything);
                    break;
                }
            }
        }
        Signs(signs)
    }
}

fn tokens(group: Node<'_>) -> Vec<Node<'_>> {
    let tokens = Vec::from_iter(group.children(&mut group.walk()));
    let tokens = tokens.into_iter().filter(|token| !token.is_extra());
    tokens.collect()
}

fn repeated(token: Node<'_>) -> bool {
    matches!(
        token.node_name(),
        node!(rust "token_repetition") | node!(rust "token_repetition_pattern")
    )
}

fn repetition(group: Node<'_>) -> Vec<Node<'_>> {
    let mut within = tokens(group).into_iter();
    let content = within.by_ref().skip(2);
    let content = content.take_while(|token| token.node_name() != node!(rust ")"));
    content.collect()
}

fn separator(source: &Source<'_>, group: Node<'_>) -> Sign {
    let written = compact(source.text(group));
    let between = written.rsplit_once(')').map(|(_, between)| between);
    let sign = between.map(|between| between.trim_end_matches(['+', '*', '?']));
    let sign = sign.filter(|sign| !sign.is_empty());
    sign.map_or(Sign::Anything, |sign| Sign::Token(sign.to_owned()))
}

fn sign(source: &Source<'_>, token: Node<'_>, side: Side) -> Sign {
    let text = source.text(token);
    let mut signs = text.chars();
    let bracket = match side {
        Side::Start => signs.next(),
        Side::End => signs.next_back(),
    };
    match token.node_name() {
        node!(rust "metavariable") | node!(rust "token_binding_pattern") => Sign::Anything,
        node!(rust "token_tree") | node!(rust "token_tree_pattern") => {
            Sign::Token(bracket.into_iter().collect())
        }
        _ if literal(token) => Sign::Token(token.node_name().0.to_owned()),
        _ => Sign::Token(compact(text)),
    }
}

pub(super) fn literal(token: Node<'_>) -> bool {
    matches!(
        token.node_name(),
        node!(rust "string_literal")
            | node!(rust "raw_string_literal")
            | node!(rust "char_literal")
            | node!(rust "boolean_literal")
            | node!(rust "integer_literal")
            | node!(rust "float_literal")
    )
}
