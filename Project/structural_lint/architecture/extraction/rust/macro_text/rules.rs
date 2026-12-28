use super::pieces::Pieces;
use crate::structural_lint::architecture::extraction::references::{Fragment, Place, Source};
use crate::structural_lint::architecture::extraction::rust::syntax::{compact, opened_scope};
use grammar_names::{Syntax, field, node};
use std::{iter::successors, ops::Range};
use tree_sitter::Node;

struct Level<'t> {
    group: Node<'t>,
    depth: usize,
}

// DECISION: D105
pub(super) fn places(source: &Source<'_>, pattern: Node<'_>) -> Vec<Place> {
    let mut places = Vec::new();
    let mut pending = vec![Level {
        group: pattern,
        depth: 0,
    }];
    while let Some(Level { group, depth }) = pending.pop() {
        let pieces = Pieces::of(group, depth);
        let tokens = (0..pieces.len()).filter_map(|index| Some((index, pieces.token(index)?)));
        for (index, token) in tokens {
            let depth = depth + 1;
            let opened = token.node_name() == node!(rust "token_tree_pattern");
            pending.extend(opened.then_some(Level {
                group: token,
                depth,
            }));
            let variable = token.field(field!(rust "name"));
            let fragment = token.field(field!(rust "type"));
            let fragment = fragment.and_then(|fragment| match source.text(fragment) {
                "ident" => Some(Fragment::Name),
                "tt" | "pat" | "pat_param" => Some(Fragment::Tokens),
                _ => None,
            });
            places.extend(variable.zip(fragment).map(|(variable, fragment)| Place {
                variable: compact(source.text(variable)),
                fragment,
                position: pieces.position(source, index),
            }));
        }
    }
    places
}

// DECISION: D105
pub(super) fn visible(definition: Node<'_>) -> Range<usize> {
    let mut owners = successors(definition.parent(), Node::parent);
    let owner = owners.find(|owner| opened_scope(*owner).is_some());
    definition.end_byte()..owner.unwrap_or(definition).end_byte()
}
