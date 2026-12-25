use super::outcome::{Outcome, Subject};
use crate::structural_lint::languages::file_calls::{fails, own_nodes};
use crate::structural_lint::source_reading::{Code, descendants, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const LOGS: [&str; 11] = [
    "print", "println", "eprint", "eprintln", "dbg", "error", "warn", "info", "debug", "trace",
    "log",
];

#[derive(Clone, Copy)]
pub(super) enum Notice {
    Anywhere,
    BeyondLogs,
}

impl Notice {
    pub(super) fn of(subject: Subject) -> Self {
        match subject {
            Subject::Read => Self::BeyondLogs,
            Subject::Change => Self::Anywhere,
        }
    }

    fn before(answer: Option<Node<'_>>, subject: Subject, source: Code<'_>) -> Self {
        let absent = answer.is_some_and(|answer| absent(answer, source));
        if absent {
            Self::of(subject)
        } else {
            Self::Anywhere
        }
    }
}

pub(super) struct Arm<'a> {
    pattern: Node<'a>,
    guards: Vec<Node<'a>>,
    answer: Option<Node<'a>>,
    outcome: Outcome,
}

impl<'a> Arm<'a> {
    pub(super) fn of(arm: Node<'a>, outcome: Outcome) -> Option<Self> {
        let whole = arm.field(field!(rust "pattern"))?;
        Some(Self {
            pattern: whole.child(0)?,
            guards: whole.field(field!(rust "condition")).into_iter().collect(),
            answer: arm.field(field!(rust "value")),
            outcome,
        })
    }

    pub(super) fn of_condition(
        condition: Node<'a>,
        branch: Option<Node<'a>>,
        outcome: Outcome,
    ) -> Option<Self> {
        let guards: Vec<_> = condition
            .parent()
            .filter(|chain| chain.node_name() == node!(rust "let_chain"))
            .map(values)
            .unwrap_or_default()
            .into_iter()
            .filter(|part| part.start_byte() >= condition.end_byte())
            .collect();
        Some(Self {
            pattern: condition.field(field!(rust "pattern"))?,
            guards,
            answer: branch.and_then(|branch| {
                branch
                    .field(field!(rust "consequence"))
                    .or_else(|| branch.field(field!(rust "body")))
            }),
            outcome,
        })
    }

    pub(super) fn guarded(&self) -> bool {
        !self.guards.is_empty()
    }

    pub(super) fn catches_error(&self, source: Code<'_>) -> bool {
        catches(self.pattern, self.outcome, source)
    }

    pub(super) fn loses_error(&self, source: Code<'_>) -> bool {
        let seen = self.guards.iter().any(|guard| self.reads(*guard, source));
        self.catches_error(source) && !seen && !self.handles(source)
    }

    pub(super) fn takes_the_rest(&self, source: Code<'_>) -> bool {
        let excluding = self
            .guards
            .iter()
            .all(|guard| self.excludes(*guard, source));
        self.catches_error(source) && excluding && self.handles(source)
    }

    fn handles(&self, source: Code<'_>) -> bool {
        let read = self.answer.is_some_and(|answer| self.reads(answer, source));
        read || !answers(self.answer, source)
    }

    fn reads(&self, part: Node<'a>, source: Code<'_>) -> bool {
        let notice = Notice::before(self.answer, self.outcome.subject, source);
        !unread(self.pattern, &scope(part, notice, source), source)
    }

    fn excludes(&self, part: Node<'a>, source: Code<'_>) -> bool {
        let inner = values(part);
        let mut parts = inner.iter();
        match part.node_name() {
            node!(rust "parenthesized_expression") => {
                parts.all(|part| self.excludes(*part, source))
            }
            node!(rust "unary_expression") => {
                let alternatives = descendants(part)
                    .into_iter()
                    .any(|inner| operator(inner, source) == Some("||"));
                let negated = text(part, source).starts_with('!') && !alternatives;
                negated && self.reads(part, source)
            }
            node!(rust "binary_expression") => match operator(part, source) {
                Some("&&") => parts.all(|part| self.excludes(*part, source)),
                Some("||") => parts.any(|part| self.excludes(*part, source)),
                Some("!=") => self.reads(part, source),
                _ => false,
            },
            _ => false,
        }
    }
}

fn operator<'a>(expression: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    expression
        .field(field!(rust "operator"))
        .map(|operator| text(operator, source))
}

pub(super) fn closure_loses_error(closure: Node<'_>, subject: Subject, source: Code<'_>) -> bool {
    let body = closure.field(field!(rust "body"));
    let notice = Notice::before(body, subject, source);
    !closure_notices(closure, notice, source) && answers(body, source)
}

pub(super) fn closure_notices(closure: Node<'_>, notice: Notice, source: Code<'_>) -> bool {
    let named = closure.node_name() != node!(rust "closure_expression");
    let read = closure
        .field(field!(rust "body"))
        .map(|body| scope(body, notice, source))
        .unwrap_or_default();
    let parameter = closure
        .field(field!(rust "parameters"))
        .and_then(|parameters| values(parameters).into_iter().next());
    let noticed = parameter.is_some_and(|parameter| {
        let pattern = parameter.field(field!(rust "pattern"));
        !unread(pattern.unwrap_or(parameter), &read, source)
    });
    named || noticed
}

pub(super) fn rest_loses_error(binding: Node<'_>, outcome: Outcome, source: Code<'_>) -> bool {
    let rest: Vec<_> = binding
        .parent()
        .map(values)
        .unwrap_or_default()
        .into_iter()
        .filter(|item| item.start_byte() >= binding.end_byte())
        .collect();
    let notice = Notice::before(rest.last().copied(), outcome.subject, source);
    let read: Vec<_> = rest
        .iter()
        .flat_map(|item| scope(*item, notice, source))
        .collect();
    let caught = binding
        .field(field!(rust "pattern"))
        .is_some_and(|pattern| catches(pattern, outcome, source) && unread(pattern, &read, source));
    caught && rest.into_iter().all(|item| answers(Some(item), source))
}

pub(super) fn succeeds(pattern: Node<'_>, outcome: Outcome, source: Code<'_>) -> bool {
    let name = constructor(pattern, source).unwrap_or(text(pattern, source));
    name == outcome.success()
}

pub(super) fn answers(branch: Option<Node<'_>>, source: Code<'_>) -> bool {
    branch.is_none_or(|branch| {
        own_nodes(branch)
            .into_iter()
            .all(|node| !fails(node, source))
    })
}

pub(super) fn names(node: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let written = text(node, source);
    let literal = node.node_name() == node!(rust "string_content");
    if literal {
        let shown = [format!("{{{name}}}"), format!("{{{name}:")];
        return shown.iter().any(|form| written.contains(form));
    }
    written == name && !names_an_item(node)
}

fn names_an_item(node: Node<'_>) -> bool {
    let field = node.node_name() == node!(rust "field_identifier");
    let named = node.parent().is_some_and(|parent| {
        parent.node_name() == node!(rust "scoped_identifier")
            || parent.field(field!(rust "macro")) == Some(node)
    });
    field || named
}

fn absent(answer: Node<'_>, source: Code<'_>) -> bool {
    match answer.node_name() {
        node!(rust "block")
        | node!(rust "expression_statement")
        | node!(rust "return_expression") => values(answer)
            .last()
            .is_some_and(|last| absent(*last, source)),
        node!(rust "identifier") => text(answer, source) == "None",
        node!(rust "call_expression") => {
            let passed = answer
                .field(field!(rust "function"))
                .is_some_and(|function| text(function, source) == "Ok");
            let inner = answer.field(field!(rust "arguments")).map(values);
            passed && inner.is_some_and(|inner| inner.iter().any(|value| absent(*value, source)))
        }
        _ => false,
    }
}

fn scope<'a>(part: Node<'a>, notice: Notice, source: Code<'_>) -> Vec<Node<'a>> {
    match notice {
        Notice::Anywhere => descendants(part),
        Notice::BeyondLogs => beyond_logs(part, source),
    }
}

fn beyond_logs<'a>(part: Node<'a>, source: Code<'_>) -> Vec<Node<'a>> {
    let mut found = Vec::new();
    let mut pending = vec![part];
    while let Some(current) = pending.pop() {
        let logging = only_logs(current, source);
        if logging {
            continue;
        }
        pending.extend(values(current));
        found.push(current);
    }
    found
}

fn only_logs(node: Node<'_>, source: Code<'_>) -> bool {
    let all_log = |parts: Vec<Node<'_>>| parts.into_iter().all(|part| only_logs(part, source));
    match node.node_name() {
        node!(rust "macro_invocation") => node
            .field(field!(rust "macro"))
            .is_some_and(|name| LOGS.contains(&last_segment(name, source))),
        node!(rust "block") | node!(rust "expression_statement") | node!(rust "else_clause") => {
            all_log(values(node))
        }
        node!(rust "if_expression") => {
            let branches = [
                node.field(field!(rust "consequence")),
                node.field(field!(rust "alternative")),
            ];
            all_log(branches.into_iter().flatten().collect())
        }
        _ => false,
    }
}

fn catches(pattern: Node<'_>, outcome: Outcome, source: Code<'_>) -> bool {
    let general =
        |part: Node<'_>| open(part) && !text(part, source).starts_with(char::is_uppercase);
    match pattern.node_name() {
        node!(rust "or_pattern") => values(pattern)
            .into_iter()
            .any(|part| catches(part, outcome, source)),
        node!(rust "tuple_struct_pattern") => {
            constructor(pattern, source) == Some(outcome.failure())
                && values(pattern).into_iter().skip(1).all(general)
        }
        _ => general(pattern) || text(pattern, source) == outcome.failure(),
    }
}

fn open(pattern: Node<'_>) -> bool {
    matches!(
        pattern.node_name(),
        node!(rust "identifier")
            | node!(rust "_")
            | node!(rust "ref_pattern")
            | node!(rust "remaining_field_pattern")
    )
}

fn unread(pattern: Node<'_>, read: &[Node<'_>], source: Code<'_>) -> bool {
    descendants(pattern)
        .into_iter()
        .filter(|part| part.node_name() == node!(rust "identifier"))
        .map(|part| text(part, source))
        .filter(|name| !name.starts_with(char::is_uppercase))
        .all(|name| !read.iter().any(|node| names(*node, name, source)))
}

fn constructor<'a>(pattern: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let named = pattern.node_name() == node!(rust "tuple_struct_pattern");
    named
        .then(|| pattern.field(field!(rust "type")))
        .flatten()
        .map(|path| last_segment(path, source))
}
