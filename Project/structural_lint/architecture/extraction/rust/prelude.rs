use super::path_syntax::{Prefix, compact, imports, names_import, path_text};
use crate::structural_lint::architecture::extraction::references::Source;
use grammar_names::{Syntax, field, node};
use std::iter::successors;
use tree_sitter::Node;

pub(super) fn path(source: &Source<'_>, node: Node<'_>, path: String) -> String {
    let name = path.split("::").next().unwrap_or(&path);
    match origin(&path) {
        Some(origin) if !shadowed(source, node, name) => origin,
        _ => path,
    }
}

// DECISION: D136
pub fn origin(path: &str) -> Option<String> {
    let (name, suffix) = path.split_once("::").unwrap_or((path, ""));
    let origin = match name {
        "String" => "std::string::String".to_owned(),
        "Vec" => "std::vec::Vec".to_owned(),
        "Box" => "std::boxed::Box".to_owned(),
        "Default" => "std::default::Default".to_owned(),
        "Option" => "std::option::Option".to_owned(),
        "Into" => "std::convert::Into".to_owned(),
        "str" | "bool" | "char" | "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8"
        | "u16" | "u32" | "u64" | "u128" | "usize" | "f32" | "f64" => {
            format!("core::primitive::{name}")
        }
        _ => return None,
    };
    Some(match suffix.is_empty() {
        true => format!("::{origin}"),
        false => format!("::{origin}::{suffix}"),
    })
}

fn shadowed(source: &Source<'_>, node: Node<'_>, name: &str) -> bool {
    let mut parent = node.parent();
    while let Some(owner) = parent {
        let parameters = owner.field(field!(rust "type_parameters"));
        if let Some(parameters) = parameters {
            let binding = parameters
                .named_children(&mut parameters.walk())
                .any(|item| names(source, item, name));
            if binding {
                return true;
            }
        }
        let scope = matches!(
            owner.node_name(),
            node!(rust "source_file") | node!(rust "declaration_list") | node!(rust "block")
        );
        if scope {
            let binding = owner
                .named_children(&mut owner.walk())
                .any(|item| names(source, item, name));
            if binding {
                return true;
            }
        }
        let module = owner.node_name() == node!(rust "mod_item");
        if module {
            break;
        }
        parent = owner.parent();
    }
    false
}

fn names(source: &Source<'_>, item: Node<'_>, name: &str) -> bool {
    let imported = item.node_name() == node!(rust "use_declaration");
    if imported {
        return names_import(source, item, name);
    }
    item.field(field!(rust "name"))
        .is_some_and(|binding| compact(source.text(binding)) == name)
}

pub(super) struct LocalPath {
    pub(super) path: String,
    pub(super) wildcards: Vec<String>,
}

pub(super) fn local_path(source: &Source<'_>, node: Node<'_>, path: String) -> LocalPath {
    let (name, suffix) = path.split_once("::").unwrap_or((&path, ""));
    let Bindings { named, brought } = enclosing(source, node, name);
    let path = match named {
        Some(Binding::Path(bound)) if suffix.is_empty() => bound,
        Some(Binding::Path(bound)) => Prefix(&bound).join(suffix),
        Some(Binding::Opaque) | None => path,
    };
    let wildcards = brought;
    LocalPath { path, wildcards }
}

pub(super) fn brought(source: &Source<'_>, node: Node<'_>, name: &str) -> Option<Vec<String>> {
    let Bindings { named, brought } = enclosing(source, node, name);
    named.is_none().then_some(brought)
}

fn enclosing(source: &Source<'_>, node: Node<'_>, name: &str) -> Bindings {
    let mut enclosing = Bindings::default();
    for owner in successors(node.parent(), Node::parent) {
        let Bindings { named, brought } = bindings(source, owner, name);
        enclosing.brought.extend(brought);
        let last = named.is_some() || owner.node_name() == node!(rust "mod_item");
        if last {
            enclosing.named = named;
            break;
        }
    }
    enclosing
}

// DECISION: D136
enum Binding {
    Path(String),
    Opaque,
}

#[derive(Default)]
struct Bindings {
    named: Option<Binding>,
    brought: Vec<String>,
}

fn bindings(source: &Source<'_>, owner: Node<'_>, name: &str) -> Bindings {
    let block = owner.node_name() == node!(rust "block");
    match block {
        true => in_block(source, owner, name),
        false => Bindings {
            named: parameter(source, owner, name),
            brought: Vec::new(),
        },
    }
}

fn in_block(source: &Source<'_>, block: Node<'_>, name: &str) -> Bindings {
    let mut bindings = Bindings::default();
    for item in block.named_children(&mut block.walk()) {
        for import in imports(source, item) {
            match import.name.as_str() {
                "*" => bindings.brought.push(import.path),
                imported if imported == name => bindings.named = Some(Binding::Path(import.path)),
                _ => {}
            }
        }
        let declared = item
            .field(field!(rust "name"))
            .is_some_and(|binding| compact(source.text(binding)) == name);
        if declared {
            bindings.named = Some(Binding::Opaque);
        }
    }
    bindings
}

fn parameter(source: &Source<'_>, owner: Node<'_>, name: &str) -> Option<Binding> {
    let parameters = owner.field(field!(rust "type_parameters"))?;
    let parameter = parameters
        .named_children(&mut parameters.walk())
        .find(|item| {
            item.field(field!(rust "name"))
                .is_some_and(|binding| source.text(binding) == name)
        })?;
    let bound = single_bound(source, parameter);
    Some(bound.map_or(Binding::Opaque, Binding::Path))
}

fn single_bound(source: &Source<'_>, parameter: Node<'_>) -> Option<String> {
    let bounds = parameter.field(field!(rust "bounds"))?;
    let names: Vec<_> = bounds
        .named_children(&mut bounds.walk())
        .filter(|node| !node.is_extra() && node.node_name() != node!(rust "lifetime"))
        .collect();
    let [bound] = names.as_slice() else {
        return None;
    };
    path_text(source, *bound)
}

pub fn standard_macro(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "debug_assert"
            | "debug_assert_eq"
            | "debug_assert_ne"
            | "format"
            | "format_args"
            | "print"
            | "println"
            | "eprint"
            | "eprintln"
            | "write"
            | "writeln"
            | "vec"
            | "matches"
            | "panic"
            | "unreachable"
            | "todo"
            | "unimplemented"
            | "cfg"
            | "env"
            | "option_env"
            | "include_str"
            | "include_bytes"
            | "column"
            | "compile_error"
            | "concat"
            | "dbg"
            | "file"
            | "line"
            | "module_path"
            | "stringify"
            | "thread_local"
    )
}
