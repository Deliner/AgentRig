use super::collapsed_chain::collapses;
use super::discarded_result::discarded_method;
use super::error_verdict::judges;
use super::ignored_error::Subject;
use super::result_fate::{Outcome, error_lost};
use crate::structural_lint::languages::file_calls::{FileAction, file_action};
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, in_test_context, last_segment, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn inspect(call: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(action) = file_action(call, source) else {
        return;
    };
    let (subject, kind) = match action {
        FileAction::Open | FileAction::Read => (Subject::Read, Reference::SilentError),
        FileAction::Write
        | FileAction::Copy
        | FileAction::Create
        | FileAction::Rename
        | FileAction::Fill
        | FileAction::Sync
        | FileAction::Change => (Subject::Change, Reference::DiscardedResult),
    };
    let allowed = in_test_context(call, source)
        || !error_lost(call, Outcome::of(subject), source)
        || reported(call, subject, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(kind),
        line: call.start_position().row + 1,
        symbol: symbol(call, source).into(),
        actual: 1,
    });
}

fn reported(call: Node<'_>, subject: Subject, source: Code<'_>) -> bool {
    let read = match subject {
        Subject::Read => judges(call, source) || collapses(call, source),
        Subject::Change => false,
    };
    read || discarded(call, source)
}

fn discarded(call: Node<'_>, source: Code<'_>) -> bool {
    std::iter::successors(Some(call), |node| node.parent())
        .take_while(|node| node.start_byte() == call.start_byte())
        .find(|node| node.node_name() == node!(rust "expression_statement"))
        .and_then(|statement| statement.named_child(0))
        .is_some_and(|inner| discarded_method(inner, source).is_some())
}

fn symbol<'a>(call: Node<'_>, source: Code<'a>) -> &'a str {
    call.field(field!(rust "function")).map_or("", |function| {
        function.field(field!(rust "field")).map_or_else(
            || last_segment(function, source),
            |field| text(field, source),
        )
    })
}
