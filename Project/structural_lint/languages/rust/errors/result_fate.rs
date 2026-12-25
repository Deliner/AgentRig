use super::bound_name::BoundName;
use super::ignored_error::{
    Arm, DROPS, Notice, answers, closure_loses_error, closure_notices, rest_loses_error, succeeds,
};
use super::outcome::{Carrier, Outcome, Subject};
use crate::structural_lint::languages::file_calls::{
    fails, file_action, leaves, own_nodes, returned_scope,
};
use crate::structural_lint::source_reading::{Code, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use std::ops::Range;
use tree_sitter::Node;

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
        node!(rust "let_condition") => condition_loses(parent, outcome, source),
        node!(rust "match_expression") => match_loses(parent, outcome, source),
        node!(rust "for_expression") => outcome.lost_when_iterated(),
        node!(rust "closure_expression") if flattened(parent, source) => {
            outcome.lost_when_iterated()
        }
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
        node!(rust "token_tree") => outcome.emptied() && !demanded(value, source),
        _ => outcome.emptied(),
    }
}

fn demanded(value: Node<'_>, source: Code<'_>) -> bool {
    let tokens = value.parent();
    let demanding = tokens
        .and_then(|tokens| tokens.parent()?.field(field!(rust "macro")))
        .is_some_and(|name| ["assert", "ensure"].contains(&last_segment(name, source)));
    let written: String = tokens
        .map(|tokens| text(tokens, source).split_whitespace().collect())
        .unwrap_or_default();
    let present = format!("{}.is_some()", text(value, source));
    let whole = written
        .trim_start_matches(['(', '[', '{'])
        .strip_prefix(&present)
        .is_some_and(|rest| rest.starts_with([',', ')', ']', '}']));
    demanding && whole
}

fn flattened(closure: Node<'_>, source: Code<'_>) -> bool {
    closure
        .parent()
        .and_then(|arguments| arguments.parent())
        .and_then(|call| call.field(field!(rust "function")))
        .and_then(|function| function.field(field!(rust "field")))
        .is_some_and(|name| text(name, source) == "flat_map")
}

fn method_loses(access: Node<'_>, outcome: Outcome, source: Code<'_>) -> bool {
    let call = access
        .parent()
        .filter(|call| call.node_name() == node!(rust "call_expression"));
    let Some((call, field)) = call.zip(access.field(field!(rust "field"))) else {
        return outcome.emptied();
    };
    let name = text(field, source);
    let passed = ["map", "and", "and_then", "inspect"].contains(&name);
    match outcome.carrier {
        Carrier::Error => ["is_some", "is_none"].contains(&name),
        Carrier::Result | Carrier::Option if passed => error_lost(call, outcome, source),
        Carrier::Result => result_method_loses(call, name, outcome, source),
        Carrier::Option if ["is_some", "is_none", "is_some_and", "is_none_or"].contains(&name) => {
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
            let kept = logged || handler.is_some_and(|handler| stores(handler, source));
            !kept && error_lost(call, outcome, source)
        }
        "inspect_err" => {
            let read = handler
                .is_some_and(|handler| closure_notices(handler, Notice::of(subject), source));
            !read && error_lost(call, outcome, source)
        }
        "ok" => error_lost(call, outcome.carried_by(Carrier::Option), source),
        "err" => error_lost(call, outcome.carried_by(Carrier::Error), source),
        "or" | "or_else" => other_way_loses(call, name, outcome, source),
        "is_ok" | "is_err" | "is_ok_and" => check_loses(call, subject, source),
        "unwrap_or_default" | "iter" | "into_iter" => true,
        "unwrap_or" | "map_or" => answers(handler, source),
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
        "unwrap_or" | "map_or" => answers(handler(call), source),
        "unwrap_or_else" => answers(
            handler(call).and_then(|closure| closure.field(field!(rust "body"))),
            source,
        ),
        _ => true,
    }
}

fn other_way_loses(call: Node<'_>, name: &str, outcome: Outcome, source: Code<'_>) -> bool {
    let subject = outcome.subject;
    handler(call).is_some_and(|other| {
        let replaced = match other.node_name() {
            node!(rust "closure_expression") => closure_loses_error(other, subject, source),
            _ => name == "or" && answers(Some(other), source),
        };
        let given_up = match subject {
            Subject::Read => true,
            Subject::Change => has_success(other, source) || error_lost(call, outcome, source),
        };
        replaced && given_up
    })
}

fn has_success(answer: Node<'_>, source: Code<'_>) -> bool {
    let own = own_nodes(answer);
    let branches: Vec<_> = own.iter().copied().flat_map(branches).collect();
    let acted: Vec<_> = own
        .iter()
        .filter(|part| part.node_name() == node!(rust "try_expression"))
        .filter(|part| changes_a_file(**part, source))
        .map(|part| part.start_byte())
        .collect();
    own.iter()
        .filter(|part| {
            part.field(field!(rust "function"))
                .is_some_and(|function| last_segment(function, source) == "Ok")
        })
        .any(|success| {
            !acted
                .iter()
                .filter(|act| **act < success.end_byte())
                .any(|act| {
                    branches
                        .iter()
                        .filter(|branch| branch.contains(act))
                        .all(|branch| branch.contains(&success.start_byte()))
                })
        })
}

fn branches(part: Node<'_>) -> Vec<Range<usize>> {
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
        .map(|branch| branch.byte_range())
        .collect()
}

fn changes_a_file(part: Node<'_>, source: Code<'_>) -> bool {
    own_nodes(part)
        .into_iter()
        .filter_map(|call| file_action(call, source))
        .any(|action| action.changes_a_file())
}

fn handler(call: Node<'_>) -> Option<Node<'_>> {
    values(call.field(field!(rust "arguments"))?)
        .into_iter()
        .next()
}

fn stores(handler: Node<'_>, source: Code<'_>) -> bool {
    let written = handler.node_name() == node!(rust "closure_expression");
    written && closure_notices(handler, Notice::Stored, source)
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
        let uses = name.uses();
        return given_up_first(binding, &uses, outcome, source)
            || uses
                .into_iter()
                .all(|node| error_lost(node, outcome, source));
    }
    let wildcard = pattern.node_name() == node!(rust "_");
    let alternative = binding.field(field!(rust "alternative"));
    let refused = succeeds(pattern, outcome, source) && answers(alternative, source);
    wildcard || refused || rest_loses_error(binding, outcome, source)
}

fn given_up_first(
    binding: Node<'_>,
    uses: &[Node<'_>],
    outcome: Outcome,
    source: Code<'_>,
) -> bool {
    let first = match outcome.carrier {
        Carrier::Result | Carrier::Option => uses.iter().min_by_key(|node| node.start_byte()),
        Carrier::Error => None,
    };
    let check = first
        .and_then(|node| node.parent())
        .filter(|access| access.node_name() == node!(rust "field_expression"))
        .and_then(|access| access.parent());
    let refusal = check
        .and_then(|check| Check::of(check, source))
        .filter(|check| check.failed)
        .and_then(|check| check.branch?.field(field!(rust "consequence")))
        .filter(|refusal| {
            returned_scope(*refusal)
                .is_none_or(|scope| scope.byte_range().contains(&binding.start_byte()))
        });
    refusal.is_some_and(|refusal| {
        let kept = uses
            .iter()
            .any(|node| refusal.byte_range().contains(&node.start_byte()));
        let last = values(refusal).pop();
        let left = last
            .and_then(|last| match last.node_name() {
                node!(rust "expression_statement") => last.named_child(0),
                _ => Some(last),
            })
            .is_some_and(|exit| leaves(exit, source));
        left && !kept && answers(Some(refusal), source)
    })
}

fn condition_loses(condition: Node<'_>, outcome: Outcome, source: Code<'_>) -> bool {
    let branch = std::iter::successors(condition.parent(), |ancestor| ancestor.parent())
        .find(|ancestor| ancestor.node_name() != node!(rust "let_chain"));
    let otherwise = || branch.is_none_or(|branch| otherwise_loses(branch, source));
    let matched = condition
        .field(field!(rust "pattern"))
        .is_some_and(|pattern| succeeds(pattern, outcome, source));
    if matched {
        return otherwise();
    }
    Arm::of_condition(condition, branch, outcome).is_some_and(|arm| {
        let guarded = arm.guarded();
        if guarded {
            arm.catches_error(source) && !arm.takes_the_rest(source) && otherwise()
        } else {
            arm.loses_error(source)
        }
    })
}

fn match_loses(choice: Node<'_>, outcome: Outcome, source: Code<'_>) -> bool {
    let arms: Vec<_> = choice
        .field(field!(rust "body"))
        .map(values)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|arm| Arm::of(arm, outcome))
        .collect();
    let last = arms.iter().position(|arm| arm.takes_the_rest(source));
    arms.iter()
        .take(last.map_or(usize::MAX, |last| last + 1))
        .any(|arm| {
            let uses = arm.uses_of_the_whole(source);
            let given_up = !uses.is_empty()
                && uses
                    .into_iter()
                    .all(|node| error_lost(node, outcome, source));
            arm.loses_error(source) || given_up
        })
}

struct Check<'tree> {
    failed: bool,
    branch: Option<Node<'tree>>,
}

impl<'tree> Check<'tree> {
    fn of(call: Node<'tree>, source: Code<'_>) -> Option<Self> {
        let name = call
            .field(field!(rust "function"))?
            .field(field!(rust "field"))?;
        let failure = match text(name, source) {
            "is_err" | "is_none" | "is_none_or" => true,
            "is_ok" | "is_some" | "is_ok_and" | "is_some_and" => false,
            _ => return None,
        };
        let negation = call.parent().filter(|parent| {
            parent.node_name() == node!(rust "unary_expression")
                && text(*parent, source).starts_with('!')
        });
        let condition = negation.unwrap_or(call);
        let branch = condition.parent().filter(|parent| {
            parent.node_name() == node!(rust "if_expression")
                && parent.field(field!(rust "condition")) == Some(condition)
        });
        Some(Self {
            failed: failure != negation.is_some(),
            branch,
        })
    }
}

fn check_loses(call: Node<'_>, subject: Subject, source: Code<'_>) -> bool {
    match subject {
        Subject::Read => {}
        Subject::Change => return true,
    }
    let Some(Check { failed, branch }) = Check::of(call, source) else {
        return true;
    };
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
        let value = [
            node!(rust "call_expression"),
            node!(rust "scoped_identifier"),
        ];
        let certain = value.contains(&answer.node_name()) || leaves(answer, source);
        certain && fails(answer, source)
    })
}
