use crate::structural_lint::languages::file_calls::{
    FileAction, NamedPath, Route, enclosing_function, file_action, handle_openings,
};
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{ControlFlow, Kind};
use crate::structural_lint::source_reading::{Code, descendants, in_test_context, text, values};
use grammar_names::{Syntax, field};
use tree_sitter::Node;

struct Rename<'tree> {
    call: Node<'tree>,
    function: Node<'tree>,
    path: NamedPath<'tree>,
}

pub(super) fn inspect(call: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(rename) = renaming(call, source) else {
        return;
    };
    let reported = unsynced(&rename, source) && !in_test_context(call, source);
    if reported {
        output.push(Measurement {
            kind: Kind::ControlFlow(ControlFlow::UnsyncedRename),
            line: call.start_position().row + 1,
            symbol: rename.path.text(source).into(),
            actual: 1,
        });
    }
}

fn renaming<'tree>(call: Node<'tree>, source: Code<'_>) -> Option<Rename<'tree>> {
    let renames = file_action(call, source) == Some(FileAction::Rename);
    let function = renames.then(|| enclosing_function(call)).flatten()?;
    Some(Rename {
        call,
        function,
        path: argument(call, 0, source)?,
    })
}

fn unsynced(rename: &Rename<'_>, source: Code<'_>) -> bool {
    let earlier: Vec<_> = descendants(rename.function)
        .into_iter()
        .filter(|node| node.start_byte() < rename.call.start_byte())
        .filter(|node| enclosing_function(*node) == Some(rename.function))
        .collect();
    let leading = |node: &Node<'_>| {
        let route = Route {
            start: *node,
            end: rename.call,
        };
        route.passes(source)
    };
    let saved: Vec<_> = earlier
        .iter()
        .copied()
        .filter(|node| syncs(*node, rename, source))
        .filter(leading)
        .collect();
    earlier
        .into_iter()
        .filter(|node| {
            written(*node, source)
                .iter()
                .any(|path| path.same_as(&rename.path, source))
        })
        .filter(leading)
        .any(|write| {
            !saved.iter().any(|sync| {
                let route = Route {
                    start: write,
                    end: *sync,
                };
                sync.end_byte() > write.end_byte() && route.passes(source)
            })
        })
}

fn written<'a>(call: Node<'a>, source: Code<'_>) -> Vec<NamedPath<'a>> {
    let Some(action) = file_action(call, source) else {
        return Vec::new();
    };
    match action {
        FileAction::Write | FileAction::Create => argument(call, 0, source).into_iter().collect(),
        FileAction::Copy => argument(call, 1, source).into_iter().collect(),
        FileAction::Fill => opened_paths(call, source),
        FileAction::Rename
        | FileAction::Sync
        | FileAction::Change
        | FileAction::Open
        | FileAction::Read => Vec::new(),
    }
}

fn opened_paths<'a>(call: Node<'a>, source: Code<'_>) -> Vec<NamedPath<'a>> {
    handle_openings(call, source)
        .into_iter()
        .filter_map(|opened| argument(opened, 0, source))
        .collect()
}

fn syncs<'a>(call: Node<'a>, rename: &Rename<'a>, source: Code<'_>) -> bool {
    let direct = file_action(call, source) == Some(FileAction::Sync);
    let named = call
        .field(field!(rust "function"))
        .and_then(|function| function.field(field!(rust "field")))
        .is_some_and(|name| ["sync_all", "sync_data"].contains(&text(name, source)));
    let sync = direct || named;
    let same = || {
        let paths = opened_paths(call, source);
        paths.is_empty() || paths.iter().any(|path| path.same_as(&rename.path, source))
    };
    sync && same()
}

fn argument<'a>(call: Node<'a>, place: usize, source: Code<'_>) -> Option<NamedPath<'a>> {
    let arguments = values(call.field(field!(rust "arguments"))?);
    arguments
        .get(place)
        .map(|path| NamedPath::of(*path, source))
}
