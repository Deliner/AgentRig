use crate::structural_lint::languages::file_calls::{fails, leaves};
use crate::structural_lint::source_reading::{Code, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

enum Exit {
    Answer,
    Turn,
    Onward,
}

impl Exit {
    fn left(self) -> Option<Self> {
        match self {
            Self::Answer | Self::Turn => Some(self),
            Self::Onward => None,
        }
    }

    fn beyond_the_loop(self) -> Option<Self> {
        match self {
            Self::Answer => Some(self),
            Self::Turn | Self::Onward => None,
        }
    }
}

pub(super) fn always_fails(way: Option<Node<'_>>, choice: Node<'_>, source: Code<'_>) -> bool {
    let items = way.into_iter().chain(after(choice));
    sequence(items.collect(), source).is_empty()
}

fn after(choice: Node<'_>) -> Vec<Node<'_>> {
    let whole = std::iter::successors(Some(choice), |inner| {
        inner.parent().filter(|parent| {
            [
                node!(rust "else_clause"),
                node!(rust "if_expression"),
                node!(rust "expression_statement"),
            ]
            .contains(&parent.node_name())
        })
    })
    .last()
    .unwrap_or(choice);
    whole
        .parent()
        .filter(|scope| scope.node_name() == node!(rust "block"))
        .map(values)
        .unwrap_or_default()
        .into_iter()
        .filter(|item| item.start_byte() >= whole.end_byte())
        .collect()
}

fn sequence(items: Vec<Node<'_>>, source: Code<'_>) -> Vec<Exit> {
    let mut found = Vec::new();
    for item in items {
        let ways = exits(item, source);
        let every = ways.len();
        let left: Vec<_> = ways.into_iter().filter_map(Exit::left).collect();
        let ended = left.len() == every;
        found.extend(left);
        if ended {
            return found;
        }
    }
    found.push(Exit::Onward);
    found
}

fn exits(node: Node<'_>, source: Code<'_>) -> Vec<Exit> {
    let inner = values(node);
    match node.node_name() {
        node!(rust "block") => sequence(inner, source),
        node!(rust "expression_statement")
        | node!(rust "else_clause")
        | node!(rust "unsafe_block")
        | node!(rust "parenthesized_expression")
        | node!(rust "try_expression") => passed(inner.first(), source),
        node!(rust "return_expression") => leaving(inner.last(), Exit::Answer, source),
        node!(rust "break_expression") | node!(rust "continue_expression") => {
            let named = inner
                .first()
                .is_some_and(|label| label.node_name() == node!(rust "label"));
            let exit = if named { Exit::Answer } else { Exit::Turn };
            leaving(inner.last(), exit, source)
        }
        node!(rust "if_expression") | node!(rust "match_expression") => choices(node)
            .into_iter()
            .flat_map(|way| passed(way.as_ref(), source))
            .collect(),
        node!(rust "for_expression")
        | node!(rust "while_expression")
        | node!(rust "loop_expression") => {
            let ways = passed(node.field(field!(rust "body")).as_ref(), source);
            let answers = ways.into_iter().filter_map(Exit::beyond_the_loop);
            answers.chain([Exit::Onward]).collect()
        }
        node!(rust "closure_expression") | node!(rust "function_item") => vec![Exit::Onward],
        _ if surely_fails(node, source) => Vec::new(),
        _ => {
            let within = inner.into_iter().flat_map(|part| exits(part, source));
            let left = within.filter_map(Exit::left);
            left.chain([Exit::Onward]).collect()
        }
    }
}

fn choices(choice: Node<'_>) -> Vec<Option<Node<'_>>> {
    let Some(arms) = choice.field(field!(rust "body")) else {
        return vec![
            choice.field(field!(rust "consequence")),
            choice.field(field!(rust "alternative")),
        ];
    };
    values(arms)
        .into_iter()
        .map(|arm| arm.field(field!(rust "value")))
        .collect()
}

fn passed(way: Option<&Node<'_>>, source: Code<'_>) -> Vec<Exit> {
    way.map_or_else(|| vec![Exit::Onward], |way| exits(*way, source))
}

fn leaving(value: Option<&Node<'_>>, exit: Exit, source: Code<'_>) -> Vec<Exit> {
    let failed = passed(value, source).is_empty();
    if failed { Vec::new() } else { vec![exit] }
}

fn surely_fails(answer: Node<'_>, source: Code<'_>) -> bool {
    let value = [
        node!(rust "call_expression"),
        node!(rust "scoped_identifier"),
    ];
    let certain = value.contains(&answer.node_name()) || leaves(answer, source);
    certain && fails(answer, source)
}
