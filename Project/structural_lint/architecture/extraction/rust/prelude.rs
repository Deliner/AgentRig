use super::path_syntax::{
    Import, Prefix, ScopeKind, bounded_types, compact, constructed, foreign_items, imports,
    namespace, opened_scope, path_text, variant_names,
};
use crate::structural_lint::architecture::extraction::references::{Brought, Namespace, Source};
use grammar_names::{Syntax, field, node};
use std::{
    collections::{HashMap, HashSet},
    iter::successors,
};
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

    fn names_it(&self, word: Node<'_>) -> bool {
        let imported = self.leaves.iter().any(|leaf| !leaf.wildcard());
        let holder = word.parent().map(|holder| holder.node_name());
        let after = word.next_sibling().map(|after| after.node_name());
        let of_either = [holder, after] == [node!(rust "token_tree"), node!(rust "::")].map(Some);
        let declared = |item: &Node<'_>| {
            let namespace = namespace(*item);
            match word.node_name() {
                node!(rust "type_identifier") => namespace.is_some_and(Namespace::holds_types),
                _ if of_either => true,
                _ => constructed(*item) || namespace.is_some_and(Namespace::holds_values),
            }
        };
        imported || self.items.iter().any(declared)
    }

    fn holds(&self, line: Node<'_>) -> bool {
        let mut named = self.leaves.iter().filter(|leaf| !leaf.wildcard());
        named.any(|leaf| leaf.node == line)
    }
}

fn inside_the_module(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    successors(node.parent(), Node::parent).take_while(|owner| match opened_scope(*owner) {
        Some(ScopeKind::Module) => false,
        Some(ScopeKind::Block) | None => true,
    })
}

// DECISION: D136
#[derive(Clone, Copy)]
enum Asker {
    Code,
    Line,
}

#[derive(Clone, Copy)]
struct Asked<'a, 't> {
    node: Node<'t>,
    path: &'a str,
    asker: Asker,
}

impl<'a, 't> Asked<'a, 't> {
    fn by_code(node: Node<'t>, path: &'a str) -> Self {
        let asker = Asker::Code;
        Self { node, path, asker }
    }
}

struct Search<'s> {
    source: &'s Source<'s>,
    begun: HashSet<usize>,
    found: HashMap<usize, Vec<Brought>>,
}

struct Nearest<'t> {
    brought: Vec<Brought>,
    declared_in: Option<Node<'t>>,
}

// DECISION: D136
pub(super) fn brought(source: &Source<'_>, node: Node<'_>, path: &str) -> Vec<Brought> {
    let asked = Asked::by_code(node, path);
    Search::new(source, node).nearest_first(asked).brought
}

// DECISION: D136
pub(super) fn meanings(source: &Source<'_>, node: Node<'_>, path: &str) -> Vec<Vec<Brought>> {
    let asked = Asked::by_code(node, path);
    let mut search = Search::new(source, node);
    let nearest = search.nearest_first(asked);
    let bounds = match nearest.declared_in {
        Some(owner) => bounds(source, asked, owner),
        None if first(path) == "Self" => Vec::new(),
        None => return vec![nearest.brought],
    };
    let bounds = bounds.iter();
    let mut last = Vec::from_iter(bounds.map(|bound| search.through(bound, asked)));
    let unbounded = last.is_empty();
    if unbounded {
        last.push(vec![Brought::own()]);
    }
    let whole = last.into_iter();
    let whole = whole.map(|last| [nearest.brought.as_slice(), &last].concat());
    whole.collect()
}

impl<'s> Search<'s> {
    fn new(source: &'s Source<'s>, node: Node<'_>) -> Self {
        Self {
            source,
            begun: HashSet::from([node.id()]),
            found: HashMap::new(),
        }
    }

    fn nearest_first<'t>(&mut self, asked: Asked<'_, 't>) -> Nearest<'t> {
        let mut brought = Vec::new();
        let mut declared_in = None;
        let name = first(asked.path);
        let keyword = KEYWORDS.contains(&name);
        let owners = inside_the_module(asked.node).take_while(|_| !keyword);
        for owner in owners {
            let level = Level::of(self.source, owner, name);
            let declared = level.names_a_type();
            if declared {
                declared_in = Some(owner);
                break;
            }
            brought.extend(self.lines_of(&level, asked));
        }
        let mut seen = HashSet::new();
        brought.retain(|one: &Brought| seen.insert(one.clone()));
        Nearest {
            brought,
            declared_in,
        }
    }

    fn lines_of(&mut self, level: &Level<'_>, asked: Asked<'_, '_>) -> Vec<Brought> {
        let beside = level.holds(asked.node);
        let leaves = level.leaves.iter().filter(|leaf| {
            let named_alike = first(&leaf.path) == leaf.name;
            !(beside && named_alike)
        });
        let brought = leaves.flat_map(|leaf| self.through(leaf, asked));
        brought.collect()
    }

    fn through(&mut self, leaf: &Import<'_>, asked: Asked<'_, '_>) -> Vec<Brought> {
        let (name, rest) = asked.path.split_once("::").unwrap_or((asked.path, ""));
        let itself = !rest.is_empty() && name_shared_with_its_crate(&leaf.path) == Some(name);
        let mut opened = match (leaf.wildcard(), asked.asker) {
            (true, Asker::Line) => self.as_written(leaf),
            (true, Asker::Code) | (false, _) => self.followed(leaf),
        };
        opened.retain(|opened| !leaf.wildcard() || !opened.itself());
        let opened = opened.into_iter().map(|opened| {
            let own = opened.itself();
            if own {
                return opened;
            }
            let path = opened.path();
            Brought {
                named: match leaf.wildcard() {
                    true => Prefix(&path).join(name),
                    false => path,
                },
                rest: rest.to_owned(),
                certain: opened.certain && !leaf.wildcard() && !itself,
            }
        });
        opened.collect()
    }

    fn as_written(&self, leaf: &Import<'_>) -> Vec<Brought> {
        let begun = self.begun.contains(&leaf.node.id());
        let written = (!begun).then(|| Brought {
            named: standard(self.source, leaf.node, &leaf.path),
            rest: String::new(),
            certain: true,
        });
        written.into_iter().collect()
    }

    fn followed(&mut self, leaf: &Import<'_>) -> Vec<Brought> {
        let line = leaf.node.id();
        if let Some(found) = self.found.get(&line) {
            return found.clone();
        }
        let written = self.as_written(leaf);
        let begun = !self.begun.insert(line);
        if begun {
            return Vec::new();
        }
        let asked = Asked {
            node: leaf.node,
            path: &leaf.path,
            asker: Asker::Line,
        };
        let Nearest {
            mut brought,
            declared_in,
        } = self.nearest_first(asked);
        brought.extend(match declared_in {
            Some(_) => vec![Brought::own()],
            None => written,
        });
        self.begun.remove(&line);
        self.found.insert(line, brought.clone());
        brought
    }
}

pub fn name_shared_with_its_crate(path: &str) -> Option<&str> {
    let (owner, inner) = path.split_once("::")?;
    let shared = inner.rsplit("::").next() == Some(owner);
    shared.then_some(owner)
}

// DECISION: D105
pub(super) struct Opened {
    pub(super) brought: Vec<Brought>,
    pub(super) bound: bool,
}

// DECISION: D105
pub(super) fn opened(source: &Source<'_>, word: Node<'_>, local: Option<usize>) -> Opened {
    let name = &compact(source.text(word));
    let asked = Asked::by_code(word, name);
    let mut search = Search::new(source, word);
    let mut brought = Vec::new();
    for owner in inside_the_module(word) {
        let level = Level::of(source, owner, name);
        let scope = opened_scope(owner).is_some();
        let nearer = scope && local.is_some_and(|local| owner.start_byte() < local);
        let mut wildcards = level.leaves.iter().filter(|leaf| leaf.wildcard());
        let varies = wildcards.any(|leaf| variant_of_a_block(source, leaf, name));
        let bound = nearer || varies || level.names_it(word);
        if bound {
            return Opened { brought, bound };
        }
        brought.extend(search.lines_of(&level, asked));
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

fn bounds<'t>(source: &Source<'_>, asked: Asked<'_, 't>, declared_in: Node<'t>) -> Vec<Import<'t>> {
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
