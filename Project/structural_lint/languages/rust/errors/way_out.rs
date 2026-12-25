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
    Break(Option<&'a str>),
    Next(Option<&'a str>),
    Onward,
}

impl Exit<'_> {
    fn left(self) -> Option<Self> {
        match self {
            Self::Answer | Self::Break(_) | Self::Next(_) => Some(self),
            Self::Onward => None,
        }
    }

    fn answers(&self) -> bool {
        match self {
            Self::Answer => true,
            Self::Break(_) | Self::Next(_) | Self::Onward => false,
        }
    }

    fn breaks(&self, own: Option<&str>) -> bool {
        match self {
            Self::Break(label) => label.is_none_or(|label| own == Some(label)),
            Self::Answer | Self::Next(_) | Self::Onward => false,
        }
    }

    fn repeats(&self, own: Option<&str>) -> bool {
        match self {
            Self::Next(label) => label.is_none_or(|label| own == Some(label)),
            Self::Answer | Self::Break(_) | Self::Onward => false,
        }
    }

    fn past_the_block(self, own: Option<&str>) -> Self {
        match self {
            Self::Break(Some(label)) if own == Some(label) => Self::Onward,
            Self::Answer | Self::Break(_) | Self::Next(_) | Self::Onward => self,
        }
    }
}

struct Climb<'t> {
    inner: Node<'t>,
    outer: Node<'t>,
    caught: Node<'t>,
}

impl<'t> Climb<'t> {
    fn from(caught: Node<'t>) -> impl Iterator<Item = Self> {
        std::iter::successors(Some(caught), |inner| inner.parent())
            .map_while(|inner| Some((inner, inner.parent()?)))
            .take_while(|(_, outer)| !BOUNDARIES.contains(&outer.node_name()))
            .map(move |(inner, outer)| Self {
                inner,
                outer,
                caught,
            })
    }

    fn onward<'a>(&self, source: Code<'a>) -> Vec<Exit<'a>> {
        let from = |name| self.outer.field(name) == Some(self.inner);
        match self.outer.node_name() {
            node!(rust "block") => sequence(self.later(self.outer), source),
            node!(rust "return_expression") => vec![Exit::Answer],
            node!(rust "if_expression") if from(field!(rust "condition")) => {
                exits(self.outer, source)
            }
            node!(rust "match_expression") if from(field!(rust "value")) => {
                exits(self.outer, source)
            }
            node!(rust "let_declaration") if from(field!(rust "value")) => {
                let refused = self.outer.field(field!(rust "alternative"));
                let ways = refused.map(|refused| exits(refused, source));
                let kept = [Exit::Onward];
                ways.into_iter().flatten().chain(kept).collect()
            }
            node!(rust "match_arm") if from(field!(rust "pattern")) => self.past_the_guard(source),
            _ => vec![Exit::Onward],
        }
    }

    fn past_the_guard<'a>(&self, source: Code<'a>) -> Vec<Exit<'a>> {
        let arms = self.outer.parent().map(|arms| self.later(arms));
        let own = (self.inner != self.caught).then_some(self.outer);
        own.into_iter()
            .chain(arms.into_iter().flatten())
            .flat_map(|arm| passed(arm.field(field!(rust "value")).as_ref(), source))
            .collect()
    }

    fn later(&self, scope: Node<'t>) -> Vec<Node<'t>> {
        values(scope)
            .into_iter()
            .filter(|item| item.start_byte() >= self.inner.end_byte())
            .collect()
    }
}

pub(super) fn answers(branch: Option<Node<'_>>, source: Code<'_>) -> bool {
    !passed(branch.as_ref(), source).is_empty()
}

pub(super) fn leaves_with_an_answer(branch: Node<'_>, source: Code<'_>) -> bool {
    exits(branch, source).iter().any(Exit::answers)
}

pub(super) fn always_fails(way: Option<Node<'_>>, choice: Node<'_>, source: Code<'_>) -> bool {
    let mut ways = passed(way.as_ref(), source);
    for climb in Climb::from(choice) {
        let every = ways.len();
        let left: Vec<_> = ways.into_iter().filter_map(Exit::left).collect();
        let goes_on = left.len() < every;
        let next = goes_on.then(|| climb.onward(source));
        ways = left.into_iter().chain(next.into_iter().flatten()).collect();
        ways = past_the_block(ways, climb.outer, source);
    }
    ways.is_empty()
}

fn past_the_block<'a>(ways: Vec<Exit<'a>>, scope: Node<'_>, source: Code<'a>) -> Vec<Exit<'a>> {
    let named = scope.node_name() == node!(rust "block");
    let own = named.then(|| label(scope, source)).flatten();
    ways.into_iter()
        .map(|exit| exit.past_the_block(own))
        .collect()
}

fn sequence<'a>(items: Vec<Node<'_>>, source: Code<'a>) -> Vec<Exit<'a>> {
    let mut found = Vec::new();
    for item in items {
        let ways = exits(item, source);
        let every = ways.len();
        let left: Vec<_> = ways.into_iter().filter_map(Exit::left).collect();
        let ended = left.len() == every && carried(item, source);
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
        node!(rust "block") => past_the_block(sequence(inner, source), node, source),
        node!(rust "return_expression") => leaving(inner.last(), Exit::Answer, source),
        node!(rust "break_expression") => {
            leaving(inner.last(), Exit::Break(label(node, source)), source)
        }
        node!(rust "continue_expression") => vec![Exit::Next(label(node, source))],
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
        _ => sequence(inner, source),
    }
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
    let ended = endless && !ways.iter().any(|exit| exit.breaks(own));
    let left = ways
        .into_iter()
        .filter(|exit| !exit.breaks(own) && !exit.repeats(own))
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
