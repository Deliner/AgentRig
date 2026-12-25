use crate::structural_lint::languages::file_calls::{fails, own_nodes};
use crate::structural_lint::source_reading::{Code, descendants, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const LOGS: [&str; 11] = [
    "print", "println", "eprint", "eprintln", "dbg", "error", "warn", "info", "debug", "trace",
    "log",
];

#[derive(Clone, Copy)]
pub(super) enum Subject {
    Read,
    Change,
}

#[derive(Clone, Copy)]
pub(super) enum Notice {
    Anywhere,
    BeyondLogs,
}

impl Subject {
    pub(super) fn notice(self) -> Notice {
        match self {
            Self::Read => Notice::BeyondLogs,
            Self::Change => Notice::Anywhere,
        }
    }

    fn notice_before(self, answer: Option<Node<'_>>, source: Code<'_>) -> Notice {
        let absent = answer.is_some_and(|answer| absent(answer, source));
        if absent {
            self.notice()
        } else {
            Notice::Anywhere
        }
    }
}

pub(super) struct Arm<'a> {
    pattern: Node<'a>,
    guard: Option<Node<'a>>,
    answer: Option<Node<'a>>,
}

impl<'a> Arm<'a> {
    fn of(arm: Node<'a>) -> Option<Self> {
        let whole = arm.field(field!(rust "pattern"))?;
        Some(Self {
            pattern: whole.child(0)?,
            guard: whole.field(field!(rust "condition")),
            answer: arm.field(field!(rust "value")),
        })
    }

    pub(super) fn of_condition(condition: Node<'a>, answer: Option<Node<'a>>) -> Option<Self> {
        Some(Self {
            pattern: condition.field(field!(rust "pattern"))?,
            guard: None,
            answer,
        })
    }

    fn reads(&self, part: Option<Node<'a>>, subject: Subject, source: Code<'_>) -> bool {
        let notice = subject.notice_before(self.answer, source);
        !unread(self.pattern, &scopes(&[part], notice, source), source)
    }

    pub(super) fn excludes(&self, part: Node<'a>, subject: Subject, source: Code<'_>) -> bool {
        let inner = values(part);
        let mut parts = inner.iter();
        match part.node_name() {
            node!(rust "parenthesized_expression") => {
                parts.all(|part| self.excludes(*part, subject, source))
            }
            node!(rust "unary_expression") => {
                let alternatives = descendants(part)
                    .into_iter()
                    .any(|inner| operator(inner, source) == Some("||"));
                let negated = text(part, source).starts_with('!') && !alternatives;
                negated && self.reads(Some(part), subject, source)
            }
            node!(rust "binary_expression") => match operator(part, source) {
                Some("&&") => parts.all(|part| self.excludes(*part, subject, source)),
                Some("||") => parts.any(|part| self.excludes(*part, subject, source)),
                Some("!=") => self.reads(Some(part), subject, source),
                _ => false,
            },
            _ => false,
        }
    }
}

pub(super) fn arm_loses_error(arm: Node<'_>, subject: Subject, source: Code<'_>) -> bool {
    Arm::of(arm).is_some_and(|arm| {
        let read = [arm.guard, arm.answer]
            .into_iter()
            .any(|part| arm.reads(part, subject, source));
        catches_error(arm.pattern, source) && !read && answers(arm.answer, source)
    })
}

pub(super) fn arm_takes_the_rest(arm: Node<'_>, subject: Subject, source: Code<'_>) -> bool {
    Arm::of(arm).is_some_and(|arm| {
        let caught = catches_error(arm.pattern, source);
        let excluding = caught
            && arm
                .guard
                .is_none_or(|guard| arm.excludes(guard, subject, source));
        let handled = arm.reads(arm.answer, subject, source) || !answers(arm.answer, source);
        excluding && handled
    })
}

fn operator<'a>(expression: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    expression
        .field(field!(rust "operator"))
        .map(|operator| text(operator, source))
}

pub(super) fn branch_loses_error(
    pattern: Node<'_>,
    branch: Option<Node<'_>>,
    subject: Subject,
    source: Code<'_>,
) -> bool {
    let notice = subject.notice_before(branch, source);
    let read = scopes(&[branch], notice, source);
    catches_error(pattern, source) && unread(pattern, &read, source) && answers(branch, source)
}

pub(super) fn closure_loses_error(closure: Node<'_>, subject: Subject, source: Code<'_>) -> bool {
    let body = closure.field(field!(rust "body"));
    let notice = subject.notice_before(body, source);
    !closure_notices(closure, notice, source) && answers(body, source)
}

pub(super) fn closure_notices(closure: Node<'_>, notice: Notice, source: Code<'_>) -> bool {
    let named = closure.node_name() != node!(rust "closure_expression");
    let read = scopes(&[closure.field(field!(rust "body"))], notice, source);
    let parameter = closure
        .field(field!(rust "parameters"))
        .and_then(|parameters| values(parameters).into_iter().next());
    let noticed = parameter.is_some_and(|parameter| {
        let pattern = parameter.field(field!(rust "pattern"));
        !unread(pattern.unwrap_or(parameter), &read, source)
    });
    named || noticed
}

pub(super) fn success(pattern: Node<'_>, source: Code<'_>) -> bool {
    constructor(pattern, source).is_some_and(|name| ["Ok", "Some"].contains(&name))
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

fn scopes<'a>(parts: &[Option<Node<'a>>], notice: Notice, source: Code<'_>) -> Vec<Node<'a>> {
    let parts = parts.iter().copied().flatten();
    match notice {
        Notice::Anywhere => parts.flat_map(descendants).collect(),
        Notice::BeyondLogs => parts.flat_map(|part| beyond_logs(part, source)).collect(),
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

fn catches_error(pattern: Node<'_>, source: Code<'_>) -> bool {
    match pattern.node_name() {
        node!(rust "or_pattern") => values(pattern)
            .into_iter()
            .any(|part| catches_error(part, source)),
        node!(rust "tuple_struct_pattern") => {
            constructor(pattern, source) == Some("Err")
                && values(pattern)
                    .into_iter()
                    .skip(1)
                    .all(|part| open(part) && !text(part, source).starts_with(char::is_uppercase))
        }
        _ => open(pattern),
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

pub(super) fn unread(pattern: Node<'_>, read: &[Node<'_>], source: Code<'_>) -> bool {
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
