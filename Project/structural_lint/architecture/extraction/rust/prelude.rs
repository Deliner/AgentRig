use super::standard_library::origin;
use super::syntax::{
    Import, Prefix, ScopeKind, asked_in, bounded_types, compact, conditions_in_a_list, constructed,
    foreign_items, imports, in_every_build, namespace, opened_scope, path_text, variant_names,
};
use crate::structural_lint::architecture::extraction::references::{
    BlockNames, Brought, MacroCall, Namespace, Opening, Source,
};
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

fn first(path: &str) -> &str {
    path.split("::").next().unwrap_or(path)
}

fn shadowed(source: &Source<'_>, node: Node<'_>, name: &str) -> bool {
    for owner in successors(node.parent(), Node::parent) {
        let level = Level::of(source, owner, name);
        let declared = level.always_names_a_type();
        match opened_scope(owner) {
            Some(ScopeKind::Module) => return level.names_a_type() || !level.leaves.is_empty(),
            Some(ScopeKind::Block) | None if declared => return true,
            Some(ScopeKind::Block) | None => {}
        }
    }
    false
}

struct Stated<T> {
    written: T,
    conditions: Vec<String>,
}

// DECISION: D136
struct Level<'t> {
    items: Vec<Stated<Node<'t>>>,
    leaves: Vec<Stated<Import<'t>>>,
}

impl<'t> Level<'t> {
    fn of(source: &Source<'_>, owner: Node<'t>, name: &str) -> Self {
        let list = match opened_scope(owner) {
            Some(_) => Some(owner),
            None => owner.field(field!(rust "type_parameters")),
        };
        let listed = list.map(|list| Vec::from_iter(list.named_children(&mut list.walk())));
        let listed = listed.unwrap_or_default();
        let mut items = declared_in(source, &listed, name);
        for (index, block) in listed.iter().enumerate() {
            let foreign = declared_in(source, &foreign_items(*block), name);
            items.extend(foreign.into_iter().map(
                |Stated {
                     written,
                     conditions,
                 }| {
                    let around = conditions_in_a_list(source, &listed, index);
                    let conditions = [around, conditions].concat();
                    Stated {
                        written,
                        conditions,
                    }
                },
            ));
        }
        let mut leaves = Vec::new();
        for (index, line) in listed.iter().enumerate() {
            let imports = imports(source, *line).into_iter();
            let asked = imports.filter(|leaf| leaf.wildcard() || leaf.name == name);
            leaves.extend(asked.map(|written| Stated {
                written,
                conditions: conditions_in_a_list(source, &listed, index),
            }));
        }
        leaves.sort_by_key(|leaf| leaf.written.wildcard());
        Self { items, leaves }
    }

    fn types(&self) -> impl Iterator<Item = &Stated<Node<'t>>> {
        self.items.iter().filter(|item| {
            let namespace = namespace(item.written);
            namespace.is_some_and(Namespace::holds_types)
        })
    }

    fn names_a_type(&self) -> bool {
        self.types().next().is_some()
    }

    fn always_names_a_type(&self) -> bool {
        let written = self.types().map(|item| item.conditions.clone());
        in_every_build(&Vec::from_iter(written))
    }

    fn sometimes_itself(&self) -> Option<Brought> {
        let written = self.types().flat_map(|item| item.conditions.clone());
        let conditions = Vec::from_iter(written);
        self.names_a_type()
            .then(|| Brought::own().under(&conditions))
    }

    fn always_names_it(&self, word: Node<'_>) -> bool {
        let named = self.leaves.iter().filter(|leaf| !leaf.written.wildcard());
        let imported = named.map(|leaf| leaf.conditions.clone());
        let holder = word.parent().map(|holder| holder.node_name());
        let after = word.next_sibling().map(|after| after.node_name());
        let of_either = [holder, after] == [node!(rust "token_tree"), node!(rust "::")].map(Some);
        let declared = |item: &&Stated<Node<'_>>| {
            let namespace = namespace(item.written);
            let of_types = namespace.is_some_and(Namespace::holds_types);
            let value = constructed(item.written) || namespace.is_some_and(Namespace::holds_values);
            let constant = namespace.is_some_and(Namespace::holds_constants);
            match asked_in(word) {
                Namespace::Types => of_types,
                Namespace::Values if of_either => true,
                Namespace::Values => value,
                Namespace::Constants => constant,
                Namespace::Arguments => of_types || constant,
            }
        };
        let declared = self.items.iter().filter(declared);
        let declared = declared.map(|item| item.conditions.clone());
        in_every_build(&Vec::from_iter(imported.chain(declared)))
    }

    fn holds(&self, line: Node<'_>) -> bool {
        let leaves = self.leaves.iter().map(|leaf| &leaf.written);
        let mut named = leaves.filter(|leaf| !leaf.wildcard());
        named.any(|leaf| leaf.node == line)
    }
}

fn declared_in<'t>(source: &Source<'_>, list: &[Node<'t>], name: &str) -> Vec<Stated<Node<'t>>> {
    let named = list.iter().enumerate().filter(|(_, item)| {
        let written = item.field(field!(rust "name"));
        let written = written.filter(|_| namespace(**item).is_some());
        written.is_some_and(|written| compact(source.text(written)) == name)
    });
    let stated = named.map(|(index, item)| Stated {
        written: *item,
        conditions: conditions_in_a_list(source, list, index),
    });
    stated.collect()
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
    let bounds = bounds.into_iter().map(|written| Stated {
        written,
        conditions: Vec::new(),
    });
    let mut last = Vec::from_iter(bounds.map(|bound| search.through(&bound, asked)));
    let unbounded = last.is_empty();
    if unbounded {
        last.push(vec![Brought::own()]);
    }
    let whole = last.into_iter().map(|last| {
        let mut whole = nearest.brought.clone();
        add_farther(&mut whole, last);
        whole
    });
    whole.collect()
}

// DECISION: D136
fn add_farther(brought: &mut Vec<Brought>, mut lines: Vec<Brought>) {
    let next = brought.last().map_or(0, |line| line.level + 1);
    lines.sort_by_key(|line| line.level);
    brought.extend(lines.into_iter().map(|line| Brought {
        level: next + line.level,
        ..line
    }));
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
            let declared = level.always_names_a_type();
            if declared {
                declared_in = Some(owner);
                break;
            }
            add_farther(&mut brought, self.lines_of(&level, asked));
            add_farther(&mut brought, Vec::from_iter(level.sometimes_itself()));
        }
        let mut seen = HashSet::new();
        brought.retain(|one| {
            let one = one.clone();
            seen.insert(Brought { level: 0, ..one })
        });
        Nearest {
            brought,
            declared_in,
        }
    }

    fn lines_of(&mut self, level: &Level<'_>, asked: Asked<'_, '_>) -> Vec<Brought> {
        let beside = level.holds(asked.node);
        let leaves = level.leaves.iter().filter(|leaf| {
            let named_alike = first(&leaf.written.path) == leaf.written.name;
            !(beside && named_alike)
        });
        let (wildcards, named): (Vec<_>, Vec<_>) = leaves.partition(|leaf| leaf.written.wildcard());
        let mut brought = Vec::new();
        for leaves in [named, wildcards] {
            let lines = leaves
                .into_iter()
                .flat_map(|leaf| self.through(leaf, asked));
            add_farther(&mut brought, lines.collect());
        }
        brought
    }

    fn through(&mut self, line: &Stated<Import<'_>>, asked: Asked<'_, '_>) -> Vec<Brought> {
        let leaf = &line.written;
        let (name, rest) = asked.path.split_once("::").unwrap_or((asked.path, ""));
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
            let (named, opening) = match leaf.wildcard() {
                true => (Prefix(&path).join(name), Opening::Wildcard),
                false => (path, opened.opening),
            };
            Brought {
                named,
                rest: rest.to_owned(),
                opening,
                conditions: opened.conditions,
                level: opened.level,
            }
        });
        opened
            .map(|opened| opened.under(&line.conditions))
            .collect()
    }

    fn as_written(&self, leaf: &Import<'_>) -> Vec<Brought> {
        let begun = self.begun.contains(&leaf.node.id());
        let written = (!begun).then(|| Brought {
            named: standard(self.source, leaf.node, &leaf.path),
            rest: String::new(),
            opening: Opening::Named,
            conditions: Vec::new(),
            level: 0,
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
        let last = match declared_in {
            Some(_) => vec![Brought::own()],
            None => written,
        };
        add_farther(&mut brought, last);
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
    pub(super) blocks: Vec<BlockNames>,
    pub(super) bound: bool,
}

// DECISION: D105
pub(super) fn opened(
    source: &Source<'_>,
    word: Node<'_>,
    local: Option<usize>,
    calls: impl Fn(Node<'_>) -> Vec<MacroCall>,
) -> Opened {
    let name = &compact(source.text(word));
    let asked = Asked::by_code(word, name);
    let mut search = Search::new(source, word);
    let mut blocks = Vec::new();
    for owner in inside_the_module(word) {
        let mut level = Level::of(source, owner, name);
        let scope = opened_scope(owner).is_some();
        let nearer = scope && local.is_some_and(|local| owner.start_byte() < local);
        let leaves = level.leaves.iter().map(|leaf| &leaf.written);
        let mut wildcards = leaves.filter(|leaf| leaf.wildcard());
        let varies = wildcards.any(|leaf| variant_of_a_block(source, leaf, name));
        let bound = nearer || varies || level.always_names_it(word);
        if bound {
            return Opened { blocks, bound };
        }
        level.leaves.retain(|leaf| leaf.written.wildcard());
        let calls = calls(owner);
        let lines = search.lines_of(&level, asked);
        let silent = calls.is_empty() && lines.is_empty();
        blocks.extend((!silent).then_some(BlockNames { calls, lines }));
    }
    let bound = local.is_some();
    Opened { blocks, bound }
}

fn variant_of_a_block(source: &Source<'_>, leaf: &Import<'_>, name: &str) -> bool {
    let mut owners = inside_the_module(leaf.node);
    let declared = owners.find_map(|owner| {
        let level = Level::of(source, owner, &leaf.path);
        level.items.into_iter().next().map(|item| item.written)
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
