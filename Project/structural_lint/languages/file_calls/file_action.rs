use super::function_scope::enclosing_function;
use super::handed_on::{called, handed_on};
use super::handle_binding::binding;
use super::imports::{Item, imports};
use crate::structural_lint::source_reading::{Code, descendants, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use std::collections::HashSet;
use tree_sitter::Node;

const HOLDERS: [&str; 10] = [
    "File",
    "Option",
    "Result",
    "Vec",
    "Box",
    "Rc",
    "Arc",
    "BufReader",
    "BufWriter",
    "LineWriter",
];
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
    pub fn changes_a_file(self) -> bool {
        match self {
            Self::Write
            | Self::Copy
            | Self::Create
            | Self::Rename
            | Self::Fill
            | Self::Sync
            | Self::Change => true,
            Self::Open | Self::Read => false,
        }
    }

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

pub fn handle_openings<'a>(call: Node<'a>, source: Code<'_>) -> Vec<Node<'a>> {
    let receiver = called(call).and_then(|function| function.field(field!(rust "value")));
    let first = || {
        call.field(field!(rust "arguments"))
            .map(values)
            .and_then(|arguments| arguments.into_iter().next())
    };
    receiver
        .or_else(first)
        .map(|handle| origins(handle, source))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|origin| match origin {
            Origin::Opened(opening) => Some(opening),
            Origin::Given => None,
        })
        .collect()
}

fn origins<'a>(handle: Node<'a>, source: Code<'_>) -> Vec<Origin<'a>> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut pending = vec![handle];
    while let Some(current) = pending.pop() {
        let repeated = !seen.insert(current.id());
        if repeated {
            continue;
        }
        let opened = path_action(current, source).is_some_and(FileAction::gives_handle);
        if opened {
            found.push(Origin::Opened(current));
            continue;
        }
        let named = current.node_name() == node!(rust "identifier");
        let bound = named.then(|| binding(current, source)).flatten();
        let given = named && bound.is_none() && given_file(current, source);
        found.extend(given.then_some(Origin::Given));
        pending.extend(bound.and_then(|bound| bound.value));
        pending.extend(handed_on(current, source));
    }
    found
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
    let held = !origins(receiver, source).is_empty();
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
        let kind = parameter.field(field!(rust "type"));
        named && kind.is_some_and(|kind| holds_a_file(kind, source))
    })
}

fn holds_a_file(kind: Node<'_>, source: Code<'_>) -> bool {
    let names: Vec<_> = descendants(kind)
        .into_iter()
        .filter(|part| part.node_name() == node!(rust "type_identifier"))
        .map(|part| text(part, source))
        .collect();
    names.contains(&"File") && names.iter().all(|name| HOLDERS.contains(name))
}

fn method(call: Node<'_>) -> Option<Node<'_>> {
    called(call).filter(|function| function.node_name() == node!(rust "field_expression"))
}
