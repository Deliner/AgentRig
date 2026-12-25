use super::bound_name::BoundName;
use super::ignored_error::{
    Arm, Notice, Subject, answers, arm_loses_error, arm_takes_the_rest, branch_loses_error,
    closure_loses_error, closure_notices, success,
};
use crate::structural_lint::languages::file_calls::{fails, leaves, own_nodes};
use crate::structural_lint::source_reading::{Code, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const DROPS: [&str; 3] = ["drop", "mem::drop", "std::mem::drop"];

#[derive(Clone, Copy)]
enum Carrier {
    Result,
    Option,
    Error,
}

#[derive(Clone, Copy)]
pub(super) struct Outcome {
    subject: Subject,
    carrier: Carrier,
}

impl Outcome {
    pub(super) fn of(subject: Subject) -> Self {
        Self {
            subject,
            carrier: Carrier::Result,
        }
    }

    fn emptied(self) -> bool {
        match self.carrier {
            Carrier::Result | Carrier::Error => false,
            Carrier::Option => true,
        }
    }

    fn carries_error(self) -> bool {
        match self.carrier {
            Carrier::Result | Carrier::Option => false,
            Carrier::Error => true,
        }
    }

    fn carried_by(self, carrier: Carrier) -> Self {
        Self { carrier, ..self }
    }
}

pub(super) fn error_lost(value: Node<'_>, outcome: Outcome, source: Code<'_>) -> bool {
    let Some(parent) = value.parent() else {
        return outcome.emptied();
    };
    match parent.node_name() {
        node!(rust "parenthesized_expression")
        | node!(rust "await_expression")
        | node!(rust "reference_expression") => error_lost(parent, outcome, source),
        node!(rust "field_expression") => method_loses(parent, outcome, source),
        node!(rust "expression_statement") => true,
        node!(rust "let_declaration") => binding_loses(parent, outcome, source),
        node!(rust "let_condition") | node!(rust "match_expression") if outcome.carries_error() => {
            false
        }
        node!(rust "let_condition") => condition_loses(parent, outcome.subject, source),
        node!(rust "match_expression") => match_loses(parent, outcome.subject, source),
        node!(rust "assignment_expression") => {
            let discarded = parent
                .field(field!(rust "left"))
                .is_some_and(|left| text(left, source) == "_");
            discarded || outcome.emptied()
        }
        node!(rust "arguments") => {
            let dropped = parent
                .parent()
                .and_then(|call| call.field(field!(rust "function")))
                .is_some_and(|function| DROPS.contains(&text(function, source)));
            dropped || outcome.emptied()
        }
        _ => outcome.emptied(),
    }
}

fn method_loses(access: Node<'_>, outcome: Outcome, source: Code<'_>) -> bool {
    let call = access
        .parent()
        .filter(|call| call.node_name() == node!(rust "call_expression"));
    let Some((call, field)) = call.zip(access.field(field!(rust "field"))) else {
        return outcome.emptied();
    };
    let name = text(field, source);
    let passed = ["map", "and_then", "inspect"].contains(&name);
    match outcome.carrier {
        Carrier::Error => ["is_some", "is_none"].contains(&name),
        Carrier::Result | Carrier::Option if passed => error_lost(call, outcome, source),
        Carrier::Result => result_method_loses(call, name, outcome, source),
        Carrier::Option if ["is_some", "is_none"].contains(&name) => {
            check_loses(call, outcome.subject, source)
        }
        Carrier::Option => option_method_loses(call, name, outcome, source),
    }
}

fn result_method_loses(call: Node<'_>, name: &str, outcome: Outcome, source: Code<'_>) -> bool {
    let subject = outcome.subject;
    let handler = handler(call);
    match name {
        "context" | "with_context" | "as_ref" | "as_deref" | "as_mut" => {
            error_lost(call, outcome, source)
        }
        "map_err" => {
            let logged = match subject {
                Subject::Read => false,
                Subject::Change => handler.is_some_and(|handler| logs(handler, source)),
            };
            !logged && error_lost(call, outcome, source)
        }
        "inspect_err" => {
            let read =
                handler.is_some_and(|handler| closure_notices(handler, subject.notice(), source));
            !read && error_lost(call, outcome, source)
        }
        "ok" => error_lost(call, outcome.carried_by(Carrier::Option), source),
        "err" => error_lost(call, outcome.carried_by(Carrier::Error), source),
        "or" | "or_else" => handler.is_some_and(|handler| {
            let replaced = match handler.node_name() {
                node!(rust "closure_expression") => closure_loses_error(handler, subject, source),
                _ => name == "or" && answers(Some(handler), source),
            };
            let settled = match subject {
                Subject::Read => true,
                Subject::Change => succeeds(handler, source) || error_lost(call, outcome, source),
            };
            replaced && settled
        }),
        "is_ok" | "is_err" => check_loses(call, subject, source),
        "is_ok_and" | "unwrap_or" | "unwrap_or_default" | "map_or" => true,
        "unwrap_or_else" | "map_or_else" | "is_err_and" => {
            handler.is_some_and(|handler| closure_loses_error(handler, subject, source))
        }
        _ => false,
    }
}

fn option_method_loses(call: Node<'_>, name: &str, outcome: Outcome, source: Code<'_>) -> bool {
    match name {
        "as_ref" | "as_deref" | "as_mut" | "filter" => error_lost(call, outcome, source),
        "context" | "with_context" | "ok_or" | "ok_or_else" | "unwrap" | "expect" => false,
        "unwrap_or_else" => answers(
            handler(call).and_then(|closure| closure.field(field!(rust "body"))),
            source,
        ),
        _ => true,
    }
}

fn succeeds(answer: Node<'_>, source: Code<'_>) -> bool {
    own_nodes(answer)
        .into_iter()
        .filter_map(|part| part.field(field!(rust "function")))
        .any(|function| last_segment(function, source) == "Ok")
}

fn handler(call: Node<'_>) -> Option<Node<'_>> {
    values(call.field(field!(rust "arguments"))?)
        .into_iter()
        .next()
}

fn logs(handler: Node<'_>, source: Code<'_>) -> bool {
    closure_notices(handler, Notice::Anywhere, source)
        && !closure_notices(handler, Notice::BeyondLogs, source)
}

fn binding_loses(binding: Node<'_>, outcome: Outcome, source: Code<'_>) -> bool {
    let Some(pattern) = binding.field(field!(rust "pattern")) else {
        return outcome.emptied();
    };
    if let Some(name) = BoundName::of(binding, source) {
        return name
            .uses()
            .into_iter()
            .all(|node| error_lost(node, outcome, source));
    }
    let wildcard = pattern.node_name() == node!(rust "_");
    let alternative = binding.field(field!(rust "alternative"));
    let refused =
        !outcome.carries_error() && success(pattern, source) && answers(alternative, source);
    wildcard || refused
}

fn condition_loses(condition: Node<'_>, subject: Subject, source: Code<'_>) -> bool {
    let Some(pattern) = condition.field(field!(rust "pattern")) else {
        return false;
    };
    let branch = std::iter::successors(condition.parent(), |ancestor| ancestor.parent())
        .find(|ancestor| ancestor.node_name() != node!(rust "let_chain"));
    let succeeds = success(pattern, source);
    if succeeds {
        return branch.is_none_or(|branch| otherwise_loses(branch, source));
    }
    let body = branch.and_then(|branch| branch.field(field!(rust "consequence")));
    let later: Vec<_> = condition
        .parent()
        .filter(|chain| chain.node_name() == node!(rust "let_chain"))
        .map(values)
        .unwrap_or_default()
        .into_iter()
        .filter(|part| part.start_byte() >= condition.end_byte())
        .collect();
    let alone = later.is_empty();
    if alone {
        return branch_loses_error(pattern, body, subject, source);
    }
    let excluding = Arm::of_condition(condition, body).is_some_and(|arm| {
        later
            .iter()
            .all(|part| arm.excludes(*part, subject, source))
    });
    !excluding && branch.is_none_or(|branch| otherwise_loses(branch, source))
}

fn match_loses(choice: Node<'_>, subject: Subject, source: Code<'_>) -> bool {
    let arms = choice
        .field(field!(rust "body"))
        .map(values)
        .unwrap_or_default();
    let last = arms
        .iter()
        .position(|arm| arm_takes_the_rest(*arm, subject, source));
    arms.into_iter()
        .take(last.map_or(usize::MAX, |last| last + 1))
        .any(|arm| arm_loses_error(arm, subject, source))
}

fn check_loses(check: Node<'_>, subject: Subject, source: Code<'_>) -> bool {
    match subject {
        Subject::Read => {}
        Subject::Change => return true,
    }
    let named = check
        .field(field!(rust "function"))
        .and_then(|access| access.field(field!(rust "field")))
        .is_some_and(|name| ["is_err", "is_none"].contains(&text(name, source)));
    let negation = check.parent().filter(|parent| {
        parent.node_name() == node!(rust "unary_expression")
            && text(*parent, source).starts_with('!')
    });
    let failed = named != negation.is_some();
    let condition = negation.unwrap_or(check);
    let branch = condition.parent().filter(|parent| {
        parent.node_name() == node!(rust "if_expression")
            && parent.field(field!(rust "condition")) == Some(condition)
    });
    branch.is_none_or(|branch| {
        if failed {
            answers(branch.field(field!(rust "consequence")), source)
        } else {
            otherwise_loses(branch, source)
        }
    })
}

fn otherwise_loses(branch: Node<'_>, source: Code<'_>) -> bool {
    answers(branch.field(field!(rust "alternative")), source) && !failure_follows(branch, source)
}

fn failure_follows(branch: Node<'_>, source: Code<'_>) -> bool {
    let first = std::iter::successors(Some(branch), |inner| {
        inner
            .parent()
            .filter(|parent| parent.node_name() == node!(rust "else_clause"))?
            .parent()
    })
    .last()
    .unwrap_or(branch);
    let whole = first
        .parent()
        .filter(|parent| parent.node_name() == node!(rust "expression_statement"))
        .unwrap_or(first);
    let next = whole
        .parent()
        .filter(|scope| scope.node_name() == node!(rust "block"))
        .map(values)
        .unwrap_or_default()
        .into_iter()
        .find(|item| item.start_byte() >= whole.end_byte());
    let answer = std::iter::successors(next, |item| match item.node_name() {
        node!(rust "expression_statement") | node!(rust "return_expression") => item.named_child(0),
        _ => None,
    })
    .last();
    answer.is_some_and(|answer| {
        let certain = answer.node_name() == node!(rust "call_expression") || leaves(answer, source);
        certain && fails(answer, source)
    })
}
