use super::function_scope::enclosing_function;
use super::handle_binding::binding;
use super::imports::{Item, imports};
use crate::structural_lint::source_reading::{Code, descendants, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const WRAPPERS: [&str; 3] = ["BufReader", "BufWriter", "LineWriter"];
const MODULES: [&str; 2] = ["fs", "env"];
const OPTIONS: [&str; 2] = ["OpenOptions", "File::options"];
const WRITING: [&str; 4] = [
    ".write(true)",
    ".append(true)",
    ".create(true)",
    ".create_new(true)",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    Write,
    Copy,
    Create,
    Rename,
    Fill,
    Sync,
    Change,
    Open,
    Read,
}

impl FileAction {
    fn gives_handle(self) -> bool {
        match self {
            Self::Create | Self::Open => true,
            Self::Write
            | Self::Copy
            | Self::Rename
            | Self::Fill
            | Self::Sync
            | Self::Change
            | Self::Read => false,
        }
    }
}

enum Origin<'a> {
    Opened(Node<'a>),
    Given,
}

pub fn file_action(call: Node<'_>, source: Code<'_>) -> Option<FileAction> {
    path_action(call, source).or_else(|| handle_action(call, source))
}

pub fn handle_origin<'a>(call: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let receiver = called(call)?.field(field!(rust "value"));
    let first = || {
        values(call.field(field!(rust "arguments"))?)
            .into_iter()
            .next()
    };
    match origin(receiver.or_else(first)?, source)? {
        Origin::Opened(opening) => Some(opening),
        Origin::Given => None,
    }
}

fn origin<'a>(handle: Node<'a>, source: Code<'_>) -> Option<Origin<'a>> {
    let named = handle.node_name() == node!(rust "identifier");
    if named {
        return match binding(handle, source) {
            Some(bound) => origin(bound.value?, source),
            None => given_file(handle, source).then_some(Origin::Given),
        };
    }
    descendants(handle)
        .into_iter()
        .filter(|node| path_action(*node, source).is_some_and(FileAction::gives_handle))
        .find(|opening| {
            std::iter::successors(Some(*opening), |part| part.parent())
                .take_while(|part| *part != handle)
                .filter(|part| part.node_name() == node!(rust "arguments"))
                .all(|part| part.parent().is_some_and(|call| wraps(call, source)))
        })
        .map(Origin::Opened)
        .or_else(|| origin(wrapped(handle, source)?, source))
}

fn wrapped<'a>(handle: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    match handle.node_name() {
        node!(rust "reference_expression") => values(handle).into_iter().next_back(),
        node!(rust "call_expression") => {
            let held = wraps(handle, source).then(|| handle.field(field!(rust "arguments")));
            values(held.flatten()?).into_iter().next_back()
        }
        _ => None,
    }
}

fn wraps(call: Node<'_>, source: Code<'_>) -> bool {
    called(call)
        .and_then(|function| function.field(field!(rust "path")))
        .is_some_and(|kind| WRAPPERS.contains(&last_segment(kind, source)))
}

fn path_action(call: Node<'_>, source: Code<'_>) -> Option<FileAction> {
    let function = called(call)?;
    match function.node_name() {
        node!(rust "identifier") => {
            let name = text(function, source);
            MODULES
                .into_iter()
                .map(|module| Item { module, name })
                .find(|item| known(item).is_some() && imports(function, item, source))
                .and_then(|item| known(&item))
        }
        node!(rust "scoped_identifier") => known(&Item {
            module: last_segment(function.field(field!(rust "path"))?, source),
            name: last_segment(function, source),
        }),
        node!(rust "field_expression") => opened_with_options(function, source),
        _ => None,
    }
}

fn known(item: &Item<'_>) -> Option<FileAction> {
    match (item.module, item.name) {
        ("fs", "write") => Some(FileAction::Write),
        ("fs", "copy") => Some(FileAction::Copy),
        ("fs", "rename") => Some(FileAction::Rename),
        ("fs", "remove_file" | "remove_dir" | "remove_dir_all") | ("env", "set_current_dir") => {
            Some(FileAction::Change)
        }
        ("File", "create" | "create_new") => Some(FileAction::Create),
        ("File", "sync_all" | "sync_data") => Some(FileAction::Sync),
        ("fs" | "File", "open") => Some(FileAction::Open),
        ("fs", "read" | "read_to_string") => Some(FileAction::Read),
        _ => None,
    }
}

fn opened_with_options(access: Node<'_>, source: Code<'_>) -> Option<FileAction> {
    let opens = text(access.field(field!(rust "field"))?, source) == "open";
    let receiver = text(access.field(field!(rust "value"))?, source);
    let options = opens && OPTIONS.iter().any(|name| receiver.contains(name));
    let compact: String = receiver.split_whitespace().collect();
    let writing = WRITING.iter().any(|setting| compact.contains(setting));
    let action = if writing {
        FileAction::Create
    } else {
        FileAction::Open
    };
    options.then_some(action)
}

fn handle_action(call: Node<'_>, source: Code<'_>) -> Option<FileAction> {
    let access = method(call)?;
    let action = match text(access.field(field!(rust "field"))?, source) {
        "write" | "write_all" | "flush" => FileAction::Fill,
        "sync_all" | "sync_data" => FileAction::Sync,
        "read_to_string" | "read_to_end" => FileAction::Read,
        _ => return None,
    };
    let receiver = access.field(field!(rust "value"))?;
    let held = origin(receiver, source).is_some();
    held.then_some(action)
}

fn given_file(receiver: Node<'_>, source: Code<'_>) -> bool {
    let parameters = enclosing_function(receiver)
        .and_then(|function| function.field(field!(rust "parameters")))
        .map(values)
        .unwrap_or_default();
    parameters.into_iter().any(|parameter| {
        let named = parameter
            .field(field!(rust "pattern"))
            .is_some_and(|pattern| text(pattern, source) == text(receiver, source));
        let file = parameter.field(field!(rust "type")).is_some_and(|kind| {
            descendants(kind).into_iter().any(|part| {
                part.node_name() == node!(rust "type_identifier") && text(part, source) == "File"
            })
        });
        named && file
    })
}

fn called(call: Node<'_>) -> Option<Node<'_>> {
    let direct = call.node_name() == node!(rust "call_expression");
    direct
        .then(|| call.field(field!(rust "function")))
        .flatten()
}

fn method(call: Node<'_>) -> Option<Node<'_>> {
    called(call).filter(|function| function.node_name() == node!(rust "field_expression"))
}
