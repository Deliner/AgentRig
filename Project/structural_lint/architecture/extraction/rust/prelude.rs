use super::path_syntax::{
    Import, Prefix, ScopeKind, bounded_types, compact, foreign_items, imports, namespace,
    opened_scope, path_text, variant_names,
};
use crate::structural_lint::architecture::extraction::references::{Brought, Namespace, Source};
use grammar_names::{Syntax, field};
use std::iter::successors;
use tree_sitter::Node;

const KEYWORDS: [&str; 5] = ["", "crate", "self", "super", "Self"];

pub(super) fn standard(source: &Source<'_>, node: Node<'_>, path: &str) -> String {
    let name = first(path);
    match origin(path) {
        Some(origin) if !shadowed(source, node, name) => origin,
        _ => path.to_owned(),
    }
}

// DECISION: D136
pub fn origin(path: &str) -> Option<String> {
    let (name, suffix) = path.split_once("::").unwrap_or((path, ""));
    let owner = owner(name)?;
    Some(match suffix.is_empty() {
        true => format!("::{owner}::{name}"),
        false => format!("::{owner}::{name}::{suffix}"),
    })
}

fn owner(name: &str) -> Option<&'static str> {
    Some(match name {
        "String" | "ToString" => "std::string",
        "Vec" => "std::vec",
        "Box" => "std::boxed",
        "Default" => "std::default",
        "Option" => "std::option",
        "Result" => "std::result",
        "ToOwned" => "std::borrow",
        "Clone" => "std::clone",
        "Into" | "From" | "AsRef" | "AsMut" | "TryFrom" | "TryInto" => "std::convert",
        "Copy" | "Send" | "Sized" | "Sync" | "Unpin" => "std::marker",
        "Drop" | "Fn" | "FnMut" | "FnOnce" => "std::ops",
        "PartialEq" | "PartialOrd" | "Eq" | "Ord" => "std::cmp",
        "Iterator"
        | "IntoIterator"
        | "Extend"
        | "DoubleEndedIterator"
        | "ExactSizeIterator"
        | "FromIterator" => "std::iter",
        "Future" | "IntoFuture" => "std::future",
        "str" | "bool" | "char" | "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8"
        | "u16" | "u32" | "u64" | "u128" | "usize" | "f32" | "f64" => "core::primitive",
        _ => return None,
    })
}

fn first(path: &str) -> &str {
    path.split("::").next().unwrap_or(path)
}

fn shadowed(source: &Source<'_>, node: Node<'_>, name: &str) -> bool {
    for owner in successors(node.parent(), Node::parent) {
        let level = Level::of(source, owner, name);
        let declared = level.names_a_type();
        match opened_scope(owner) {
            Some(ScopeKind::Module) => return declared || !level.leaves.is_empty(),
            Some(ScopeKind::Block) | None if declared => return true,
            Some(ScopeKind::Block) | None => {}
        }
    }
    false
}

// DECISION: D136
struct Level<'t> {
    items: Vec<Node<'t>>,
    leaves: Vec<Import<'t>>,
}

impl<'t> Level<'t> {
    fn of(source: &Source<'_>, owner: Node<'t>, name: &str) -> Self {
        let list = match opened_scope(owner) {
            Some(_) => Some(owner),
            None => owner.field(field!(rust "type_parameters")),
        };
        let listed = list.map(|list| Vec::from_iter(list.named_children(&mut list.walk())));
        let listed = listed.unwrap_or_default();
        let foreign = listed.iter().flat_map(|item| foreign_items(*item));
        let items = listed.iter().copied().chain(foreign).filter(|item| {
            let written = item.field(field!(rust "name"));
            let written = written.filter(|_| namespace(*item).is_some());
            written.is_some_and(|written| compact(source.text(written)) == name)
        });
        let items = Vec::from_iter(items);
        let imports = listed.iter().flat_map(|item| imports(source, *item));
        let imports = imports.filter(|leaf| leaf.wildcard() || leaf.name == name);
        let mut leaves = Vec::from_iter(imports);
        leaves.sort_by_key(Import::wildcard);
        Self { items, leaves }
    }

    fn names_a_type(&self) -> bool {
        self.items.iter().any(|item| {
            let namespace = namespace(*item);
            namespace.is_some_and(Namespace::holds_types)
        })
    }

    fn names_it(&self) -> bool {
        let imported = self.leaves.iter().any(|leaf| !leaf.wildcard());
        imported || !self.items.is_empty()
    }
}

fn inside_the_module(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    successors(node.parent(), Node::parent).take_while(|owner| match opened_scope(*owner) {
        Some(ScopeKind::Module) => false,
        Some(ScopeKind::Block) | None => true,
    })
}

// DECISION: D136
struct Asked<'a, 't> {
    node: Node<'t>,
    path: &'a str,
    passed: &'a [usize],
}

struct Nearest<'t> {
    brought: Vec<Brought>,
    declared_in: Option<Node<'t>>,
}

// DECISION: D136
pub(super) fn brought(source: &Source<'_>, node: Node<'_>, path: &str) -> Vec<Brought> {
    let passed = &[node.id()];
    nearest_first(source, &Asked { node, path, passed }).brought
}

// DECISION: D136
pub(super) fn meanings(source: &Source<'_>, node: Node<'_>, path: &str) -> Vec<Vec<Brought>> {
    let passed = &[node.id()];
    let asked = Asked { node, path, passed };
    let nearest = nearest_first(source, &asked);
    let bounds = match nearest.declared_in {
        Some(owner) => bounds(source, &asked, owner),
        None if first(path) == "Self" => Vec::new(),
        None => return vec![nearest.brought],
    };
    let bounds = bounds.iter().map(|bound| through(source, bound, &asked));
    let mut last = Vec::from_iter(bounds);
    let unbounded = last.is_empty();
    if unbounded {
        last.push(vec![Brought {
            named: "self".into(),
            rest: String::new(),
            certain: true,
        }]);
    }
    let whole = last.into_iter();
    let whole = whole.map(|last| [nearest.brought.as_slice(), &last].concat());
    whole.collect()
}

fn nearest_first<'t>(source: &Source<'_>, asked: &Asked<'_, 't>) -> Nearest<'t> {
    let mut brought = Vec::new();
    let name = first(asked.path);
    let keyword = KEYWORDS.contains(&name);
    let owners = inside_the_module(asked.node).take_while(|_| !keyword);
    for owner in owners {
        let level = Level::of(source, owner, name);
        let declared = level.names_a_type();
        if declared {
            let declared_in = Some(owner);
            return Nearest {
                brought,
                declared_in,
            };
        }
        let leaves = level.leaves.iter();
        brought.extend(leaves.flat_map(|leaf| through(source, leaf, asked)));
    }
    Nearest {
        brought,
        declared_in: None,
    }
}

fn through(source: &Source<'_>, leaf: &Import<'_>, asked: &Asked<'_, '_>) -> Vec<Brought> {
    let followed = asked.passed.contains(&leaf.node.id());
    if followed {
        return Vec::new();
    }
    let passed = &[asked.passed, &[leaf.node.id()]].concat();
    let inner = Asked {
        node: leaf.node,
        path: &leaf.path,
        passed,
    };
    let as_written = leaf.wildcard() && asked.passed.len() > 1;
    let mut opened = match as_written {
        true => Vec::new(),
        false => nearest_first(source, &inner).brought,
    };
    opened.push(Brought {
        named: standard(source, leaf.node, &leaf.path),
        rest: String::new(),
        certain: true,
    });
    let (name, rest) = asked.path.split_once("::").unwrap_or((asked.path, ""));
    let itself = !rest.is_empty() && leaf.path.starts_with(&format!("{name}::"));
    let opened = opened.into_iter().map(|opened| {
        let path = opened.path();
        let named = match leaf.wildcard() {
            true => Prefix(&path).join(name),
            false => path,
        };
        let certain = opened.certain && !leaf.wildcard() && !itself;
        let rest = rest.to_owned();
        Brought {
            named,
            rest,
            certain,
        }
    });
    opened.collect()
}

// DECISION: D105
pub(super) struct Opened {
    pub(super) brought: Vec<Brought>,
    pub(super) bound: bool,
}

// DECISION: D105
pub(super) fn opened(source: &Source<'_>, word: Node<'_>, local: Option<usize>) -> Opened {
    let name = &compact(source.text(word));
    let asked = Asked {
        node: word,
        path: name,
        passed: &[word.id()],
    };
    let mut brought = Vec::new();
    for owner in inside_the_module(word) {
        let level = Level::of(source, owner, name);
        let scope = opened_scope(owner).is_some();
        let nearer = scope && local.is_some_and(|local| owner.start_byte() < local);
        let mut wildcards = level.leaves.iter().filter(|leaf| leaf.wildcard());
        let varies = wildcards.any(|leaf| variant_of_a_block(source, leaf, name));
        let bound = nearer || varies || level.names_it();
        if bound {
            return Opened { brought, bound };
        }
        let leaves = level.leaves.iter();
        brought.extend(leaves.flat_map(|leaf| through(source, leaf, &asked)));
    }
    let bound = local.is_some();
    Opened { brought, bound }
}

fn variant_of_a_block(source: &Source<'_>, leaf: &Import<'_>, name: &str) -> bool {
    let mut owners = inside_the_module(leaf.node);
    let declared = owners.find_map(|owner| {
        let level = Level::of(source, owner, &leaf.path);
        level.items.into_iter().next()
    });
    let mut variants = declared.into_iter().flat_map(variant_names);
    variants.any(|variant| compact(source.text(variant)) == name)
}

fn bounds<'t>(
    source: &Source<'_>,
    asked: &Asked<'_, 't>,
    declared_in: Node<'t>,
) -> Vec<Import<'t>> {
    let name = first(asked.path);
    let mut owners = Vec::new();
    for owner in inside_the_module(asked.node) {
        owners.push(owner);
        let last = owner == declared_in;
        if last {
            break;
        }
    }
    let predicates = owners.into_iter().flat_map(bounded_types);
    let named = predicates.filter(|bounded| compact(source.text(bounded.name)) == name);
    let bounds = named.flat_map(|bounded| {
        let list = bounded.bounds;
        Vec::from_iter(list.named_children(&mut list.walk()))
    });
    let paths = bounds.filter_map(|node| {
        Some(Import {
            node,
            name: name.to_owned(),
            path: path_text(source, node)?,
            only_module: false,
        })
    });
    paths.collect()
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
