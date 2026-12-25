use crate::structural_lint::languages::file_calls::{fails, leaves};
use crate::structural_lint::source_reading::{Code, text, values};
use grammar_names::{NodeName, Syntax, field, node};
use tree_sitter::Node;

const ALTERNATIVES: [&str; 3] = ["or", "unwrap_or", "map_or"];
const BOUNDARIES: [NodeName; 6] = [
    node!(rust "closure_expression"),
    node!(rust "function_item"),
    node!(rust "async_block"),
    node!(rust "for_expression"),
    node!(rust "while_expression"),
    node!(rust "loop_expression"),
];

enum Exit<'a> {
    Answer,
    Turn(Option<&'a str>),
    Onward,
}

impl Exit<'_> {
    fn left(self) -> Option<Self> {
        match self {
            Self::Answer | Self::Turn(_) => Some(self),
            Self::Onward => None,
        }
    }

    fn turns(&self, own: Option<&str>) -> bool {
        match self {
            Self::Turn(Some(label)) => own == Some(*label),
            Self::Turn(None) => true,
            Self::Answer | Self::Onward => false,
        }
    }
}

pub(super) fn answers(branch: Option<Node<'_>>, source: Code<'_>) -> bool {
    !passed(branch.as_ref(), source).is_empty()
}

pub(super) fn always_fails(way: Option<Node<'_>>, choice: Node<'_>, source: Code<'_>) -> bool {
    let items = way.into_iter().chain(after(choice));
    sequence(items.collect(), source).is_empty()
}

fn after(choice: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut inner = choice;
    while let Some(outer) = inner
        .parent()
        .filter(|outer| !BOUNDARIES.contains(&outer.node_name()))
    {
        let scope = outer.node_name() == node!(rust "block");
        if scope {
            let later = values(outer)
                .into_iter()
                .filter(|item| item.start_byte() >= inner.end_byte());
            found.extend(later);
        }
        inner = outer;
    }
    found
}

fn sequence<'a>(items: Vec<Node<'_>>, source: Code<'a>) -> Vec<Exit<'a>> {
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

fn exits<'a>(node: Node<'_>, source: Code<'a>) -> Vec<Exit<'a>> {
    let inner = values(node);
    match node.node_name() {
        node!(rust "block") => sequence(inner, source),
        node!(rust "return_expression") => leaving(inner.last(), Exit::Answer, source),
        node!(rust "break_expression") | node!(rust "continue_expression") => {
            leaving(inner.last(), Exit::Turn(label(node, source)), source)
        }
        node!(rust "if_expression") | node!(rust "match_expression") => choices(node)
            .into_iter()
            .flat_map(|way| passed(way.as_ref(), source))
            .collect(),
        node!(rust "for_expression")
        | node!(rust "while_expression")
        | node!(rust "loop_expression") => looped(node, source),
        node!(rust "async_block") => leaving(inner.last(), Exit::Onward, source),
        node!(rust "closure_expression") | node!(rust "function_item") => vec![Exit::Onward],
        _ if surely_fails(node, source) => Vec::new(),
        _ if leaves(node, source) => vec![Exit::Answer],
        _ => composed(inner, source),
    }
}

fn composed<'a>(parts: Vec<Node<'_>>, source: Code<'a>) -> Vec<Exit<'a>> {
    let mut found = Vec::new();
    for part in parts {
        let ways = exits(part, source);
        let failed = ways.is_empty() && carried(part, source);
        if failed {
            return Vec::new();
        }
        found.extend(ways.into_iter().filter_map(Exit::left));
    }
    found.push(Exit::Onward);
    found
}

fn carried(part: Node<'_>, source: Code<'_>) -> bool {
    part.parent().is_none_or(|whole| match whole.node_name() {
        node!(rust "let_declaration") | node!(rust "binary_expression") => false,
        node!(rust "call_expression") => {
            let argued = part.node_name() == node!(rust "arguments");
            let replacing = whole
                .field(field!(rust "function"))
                .and_then(|function| function.field(field!(rust "field")))
                .is_some_and(|method| ALTERNATIVES.contains(&text(method, source)));
            !argued || !replacing
        }
        _ => true,
    })
}

fn looped<'a>(turning: Node<'_>, source: Code<'a>) -> Vec<Exit<'a>> {
    let own = label(turning, source);
    let ways = passed(turning.field(field!(rust "body")).as_ref(), source);
    let endless = turning.node_name() == node!(rust "loop_expression");
    let ended = endless && !ways.iter().any(|exit| exit.turns(own));
    let left = ways
        .into_iter()
        .filter(|exit| !exit.turns(own))
        .filter_map(Exit::left);
    left.chain((!ended).then_some(Exit::Onward)).collect()
}

fn label<'a>(turning: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    values(turning)
        .into_iter()
        .find(|part| part.node_name() == node!(rust "label"))
        .map(|name| text(name, source))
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

fn passed<'a>(way: Option<&Node<'_>>, source: Code<'a>) -> Vec<Exit<'a>> {
    way.map_or_else(|| vec![Exit::Onward], |way| exits(*way, source))
}

fn leaving<'a>(value: Option<&Node<'_>>, exit: Exit<'a>, source: Code<'a>) -> Vec<Exit<'a>> {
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
