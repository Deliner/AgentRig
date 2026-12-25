use crate::structural_lint::languages::file_calls::{
    FileAction, enclosing_function, file_action, handle_origin, leaves, viewed_path,
};
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{ControlFlow, Kind};
use crate::structural_lint::source_reading::{Code, descendants, in_test_context, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

struct Rename<'tree, 'text> {
    call: Node<'tree>,
    function: Node<'tree>,
    path: &'text str,
}

pub(super) fn inspect(call: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(rename) = renaming(call, source) else {
        return;
    };
    let unsynced = last_write(&rename, source).is_some_and(|end| !synced(&rename, end, source));
    let reported = unsynced && !in_test_context(call, source);
    if reported {
        output.push(Measurement {
            kind: Kind::ControlFlow(ControlFlow::UnsyncedRename),
            line: call.start_position().row + 1,
            symbol: rename.path.into(),
            actual: 1,
        });
    }
}

fn renaming<'tree, 'text>(call: Node<'tree>, source: Code<'text>) -> Option<Rename<'tree, 'text>> {
    let renames = file_action(call, source) == Some(FileAction::Rename);
    let function = renames.then(|| enclosing_function(call)).flatten()?;
    Some(Rename {
        call,
        function,
        path: argument(call, 0, source)?,
    })
}

fn last_write(rename: &Rename<'_, '_>, source: Code<'_>) -> Option<usize> {
    descendants(rename.function)
        .into_iter()
        .filter(|node| node.end_byte() <= rename.call.start_byte())
        .filter(|node| written(*node, source) == Some(rename.path))
        .filter(|node| reaches(*node, rename, source))
        .map(|node| node.end_byte())
        .max()
}

fn reaches(call: Node<'_>, rename: &Rename<'_, '_>, source: Code<'_>) -> bool {
    let mut inner = call;
    while let Some(outer) = inner.parent() {
        let shared = outer.byte_range().contains(&rename.call.start_byte());
        if shared {
            return !separated(inner, rename);
        }
        let left = abandons(outer, rename, source);
        if left {
            return false;
        }
        inner = outer;
    }
    true
}

fn separated(branch: Node<'_>, rename: &Rename<'_, '_>) -> bool {
    branch
        .parent()
        .is_some_and(|choice| match choice.node_name() {
            node!(rust "match_block") => true,
            node!(rust "if_expression") => {
                let otherwise = choice
                    .field(field!(rust "alternative"))
                    .is_some_and(|other| other.byte_range().contains(&rename.call.start_byte()));
                otherwise && choice.field(field!(rust "consequence")) == Some(branch)
            }
            _ => false,
        })
}

fn abandons(scope: Node<'_>, rename: &Rename<'_, '_>, source: Code<'_>) -> bool {
    let last = values(scope).into_iter().next_back();
    match scope.node_name() {
        node!(rust "return_expression") => true,
        node!(rust "block") => last.is_some_and(|last| {
            let statement = last.node_name() == node!(rust "expression_statement");
            let ending = if statement {
                last.named_child(0)
            } else {
                Some(last)
            };
            ending.is_some_and(|ending| leaves(ending, source) || turns(ending, rename))
        }),
        _ => false,
    }
}

fn turns(exit: Node<'_>, rename: &Rename<'_, '_>) -> bool {
    let unlabeled = exit.child_count() == 1;
    let jumps = matches!(
        exit.node_name(),
        node!(rust "continue_expression") | node!(rust "break_expression")
    );
    let turned = std::iter::successors(exit.parent(), |ancestor| ancestor.parent()).find(|outer| {
        matches!(
            outer.node_name(),
            node!(rust "loop_expression")
                | node!(rust "while_expression")
                | node!(rust "for_expression")
        )
    });
    let around =
        turned.is_some_and(|turned| turned.byte_range().contains(&rename.call.start_byte()));
    unlabeled && jumps && around
}

fn written<'a>(call: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    match file_action(call, source)? {
        FileAction::Write | FileAction::Create => argument(call, 0, source),
        FileAction::Copy => argument(call, 1, source),
        FileAction::Fill => argument(handle_origin(call, source)?, 0, source),
        FileAction::Rename
        | FileAction::Sync
        | FileAction::Change
        | FileAction::Open
        | FileAction::Read => None,
    }
}

fn synced(rename: &Rename<'_, '_>, written: usize, source: Code<'_>) -> bool {
    descendants(rename.function)
        .into_iter()
        .filter(|node| node.end_byte() > written && node.start_byte() < rename.call.start_byte())
        .filter(|node| syncs(*node, source) && reaches(*node, rename, source))
        .any(|sync| {
            let origin = handle_origin(sync, source);
            origin
                .and_then(|opened| argument(opened, 0, source))
                .is_none_or(|path| path == rename.path)
        })
}

fn syncs(call: Node<'_>, source: Code<'_>) -> bool {
    let called = call.node_name() == node!(rust "call_expression");
    let name = call
        .field(field!(rust "function"))
        .and_then(|function| function.field(field!(rust "field")));
    called && name.is_some_and(|name| ["sync_all", "sync_data"].contains(&text(name, source)))
}

fn argument<'a>(call: Node<'_>, place: usize, source: Code<'a>) -> Option<&'a str> {
    let arguments = values(call.field(field!(rust "arguments"))?);
    let path = viewed_path(*arguments.get(place)?, source);
    Some(text(path, source))
}
