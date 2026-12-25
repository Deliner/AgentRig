use super::ignored_error::{
    answers, arm_loses_error, branch_loses_error, closure_loses_error, mentions, success,
};
use crate::structural_lint::languages::file_calls::enclosing_function;
use crate::structural_lint::source_reading::{Code, descendants, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const DROPS: [&str; 3] = ["drop", "mem::drop", "std::mem::drop"];

#[derive(Clone, Copy)]
pub(super) enum Carrier {
    Result,
    Option,
}

impl Carrier {
    fn emptied(self) -> bool {
        match self {
            Self::Result => false,
            Self::Option => true,
        }
    }
}

pub(super) fn error_lost(value: Node<'_>, carrier: Carrier, source: Code<'_>) -> bool {
    let Some(parent) = value.parent() else {
        return carrier.emptied();
    };
    match parent.node_name() {
        node!(rust "parenthesized_expression") | node!(rust "await_expression") => {
            error_lost(parent, carrier, source)
        }
        node!(rust "field_expression") => method_loses(parent, carrier, source),
        node!(rust "expression_statement") => true,
        node!(rust "let_declaration") => binding_loses(parent, carrier, source),
        node!(rust "let_condition") => condition_loses(parent, source),
        node!(rust "match_expression") => match_loses(parent, source),
        node!(rust "assignment_expression") => {
            let discarded = parent
                .field(field!(rust "left"))
                .is_some_and(|left| text(left, source) == "_");
            discarded || carrier.emptied()
        }
        node!(rust "arguments") => {
            let dropped = parent
                .parent()
                .and_then(|call| call.field(field!(rust "function")))
                .is_some_and(|function| DROPS.contains(&text(function, source)));
            dropped || carrier.emptied()
        }
        _ => carrier.emptied(),
    }
}

fn method_loses(access: Node<'_>, carrier: Carrier, source: Code<'_>) -> bool {
    let call = access
        .parent()
        .filter(|call| call.node_name() == node!(rust "call_expression"));
    let Some((call, field)) = call.zip(access.field(field!(rust "field"))) else {
        return carrier.emptied();
    };
    let handler = call
        .field(field!(rust "arguments"))
        .and_then(|arguments| values(arguments).into_iter().next());
    let name = text(field, source);
    let passed = ["map", "and_then", "inspect"].contains(&name);
    if passed {
        return error_lost(call, carrier, source);
    }
    match carrier {
        Carrier::Result => match name {
            "map_err" | "context" | "with_context" => error_lost(call, carrier, source),
            "ok" => error_lost(call, Carrier::Option, source),
            "is_ok" | "is_err" | "is_ok_and" | "unwrap_or" | "unwrap_or_default" | "map_or" => true,
            "unwrap_or_else" | "map_or_else" | "or_else" | "is_err_and" => {
                handler.is_some_and(|handler| closure_loses_error(handler, source))
            }
            _ => false,
        },
        Carrier::Option => match name {
            "as_ref" | "as_deref" | "as_mut" | "filter" => error_lost(call, carrier, source),
            "context" | "with_context" | "ok_or" | "ok_or_else" | "unwrap" | "expect" => false,
            "unwrap_or_else" => answers(
                handler.and_then(|closure| closure.field(field!(rust "body"))),
                source,
            ),
            _ => true,
        },
    }
}

fn binding_loses(binding: Node<'_>, carrier: Carrier, source: Code<'_>) -> bool {
    let Some(pattern) = binding.field(field!(rust "pattern")) else {
        return carrier.emptied();
    };
    let named = pattern.node_name() == node!(rust "identifier");
    if named {
        return name_loses(binding, text(pattern, source), carrier, source);
    }
    let wildcard = pattern.node_name() == node!(rust "_");
    let alternative = binding.field(field!(rust "alternative"));
    let refused = success(pattern, source) && answers(alternative, source);
    wildcard || refused
}

fn name_loses(binding: Node<'_>, name: &str, carrier: Carrier, source: Code<'_>) -> bool {
    let Some(scope) = enclosing_function(binding) else {
        return carrier.emptied();
    };
    let later: Vec<_> = descendants(scope)
        .into_iter()
        .filter(|node| node.start_byte() >= binding.end_byte())
        .collect();
    let shown = later.iter().any(|node| {
        node.node_name() == node!(rust "string_content") && mentions(*node, name, source)
    });
    let mut uses = later
        .into_iter()
        .filter(|node| node.node_name() == node!(rust "identifier") && text(*node, source) == name);
    !shown && uses.all(|node| error_lost(node, carrier, source))
}

fn condition_loses(condition: Node<'_>, source: Code<'_>) -> bool {
    let Some(pattern) = condition.field(field!(rust "pattern")) else {
        return false;
    };
    let branch = std::iter::successors(condition.parent(), |ancestor| ancestor.parent())
        .find(|ancestor| ancestor.node_name() != node!(rust "let_chain"));
    let succeeds = success(pattern, source);
    if succeeds {
        let otherwise = branch.and_then(|branch| branch.field(field!(rust "alternative")));
        return answers(otherwise, source);
    }
    let body = branch.and_then(|branch| branch.field(field!(rust "consequence")));
    branch_loses_error(pattern, body, source)
}

fn match_loses(choice: Node<'_>, source: Code<'_>) -> bool {
    choice
        .field(field!(rust "body"))
        .map(values)
        .unwrap_or_default()
        .into_iter()
        .any(|arm| arm_loses_error(arm, source))
}
