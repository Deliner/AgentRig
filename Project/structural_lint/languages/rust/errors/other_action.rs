use crate::structural_lint::languages::file_calls::{
    constructs, fails, file_action, leaves, own_nodes,
};
use crate::structural_lint::source_reading::{Code, values};
use grammar_names::{Syntax, field, node};
use std::ops::Range;
use tree_sitter::Node;

#[derive(PartialEq, Eq)]
struct Span(Range<usize>);

impl Span {
    fn of(node: Node<'_>) -> Self {
        Self(node.byte_range())
    }

    fn holds(&self, inner: &Self) -> bool {
        self.0.start <= inner.0.start && inner.0.end <= self.0.end
    }

    fn follows(&self, earlier: &Self) -> bool {
        earlier.0.end <= self.0.start
    }
}

struct Paths {
    ways: Vec<Span>,
    acted: Vec<Span>,
}

impl Paths {
    fn of(own: &[Node<'_>], source: Code<'_>) -> Self {
        let mut paths = Self {
            ways: own.iter().copied().flat_map(ways).map(Span::of).collect(),
            acted: Vec::new(),
        };
        for part in own.iter().rev() {
            let acts = match part.node_name() {
                node!(rust "try_expression") => changes_a_file(*part, source),
                node!(rust "if_expression") => {
                    part.field(field!(rust "alternative")).is_some()
                        && paths.every_way_acts(*part, source)
                }
                node!(rust "match_expression") => paths.every_way_acts(*part, source),
                _ => false,
            };
            paths.acted.extend(acts.then(|| Span::of(*part)));
        }
        paths
    }

    fn every_way_acts(&self, choice: Node<'_>, source: Code<'_>) -> bool {
        let arms = choice
            .field(field!(rust "body"))
            .map(values)
            .unwrap_or_default();
        ways(choice)
            .into_iter()
            .chain(arms.into_iter().flat_map(ways))
            .all(|way| self.acts_in(&Span::of(way)) || left(way, source))
    }

    fn acts_in(&self, whole: &Span) -> bool {
        self.acted.iter().filter(|act| whole.holds(act)).any(|act| {
            !self
                .ways
                .iter()
                .filter(|way| *way != whole && whole.holds(way))
                .any(|way| way.holds(act))
        })
    }

    fn acts_before(&self, success: &Span) -> bool {
        self.acted
            .iter()
            .filter(|act| success.follows(act) || success.holds(act))
            .any(|act| {
                self.ways
                    .iter()
                    .filter(|way| way.holds(act))
                    .all(|way| way.holds(success))
            })
    }
}

pub(super) fn succeeds_without_acting(answer: Node<'_>, source: Code<'_>) -> bool {
    let own = own_nodes(answer);
    let paths = Paths::of(&own, source);
    own.into_iter()
        .filter(|part| constructs(*part, "Ok", source) || exits_well(*part, source))
        .any(|success| !paths.acts_before(&Span::of(success)))
}

fn exits_well(part: Node<'_>, source: Code<'_>) -> bool {
    let called = part.node_name() == node!(rust "call_expression");
    called && leaves(part, source) && !fails(part, source)
}

fn ways(part: Node<'_>) -> Vec<Node<'_>> {
    let chosen = match part.node_name() {
        node!(rust "if_expression") => {
            vec![field!(rust "consequence"), field!(rust "alternative")]
        }
        node!(rust "match_arm") => vec![field!(rust "value")],
        node!(rust "let_declaration") => vec![field!(rust "alternative")],
        node!(rust "while_expression") | node!(rust "for_expression") => vec![field!(rust "body")],
        _ => Vec::new(),
    };
    chosen
        .into_iter()
        .filter_map(|name| part.field(name))
        .collect()
}

fn left(way: Node<'_>, source: Code<'_>) -> bool {
    std::iter::successors(Some(way), |part| match part.node_name() {
        node!(rust "else_clause") | node!(rust "expression_statement") => part.named_child(0),
        node!(rust "block") => values(*part).pop(),
        _ => None,
    })
    .last()
    .is_some_and(|exit| leaves(exit, source))
}

fn changes_a_file(part: Node<'_>, source: Code<'_>) -> bool {
    own_nodes(part)
        .into_iter()
        .filter_map(|call| file_action(call, source))
        .any(|action| action.changes_a_file())
}
