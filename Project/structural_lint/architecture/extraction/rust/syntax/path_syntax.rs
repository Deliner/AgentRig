use crate::structural_lint::architecture::extraction::references::{
    Namespace, PathEnd, ScopedName, Source, WrittenNames,
};
use grammar_names::{Syntax, field, node};
use std::{collections::BTreeSet, iter::successors};
use tree_sitter::Node;

pub fn compact(path: &str) -> String {
    path.split_whitespace()
        .collect::<String>()
        .replace("r#", "")
}

pub fn string_literal(source: &Source<'_>, value: Node<'_>) -> Option<String> {
    let string = matches!(
        value.node_name(),
        node!(rust "string_literal") | node!(rust "raw_string_literal")
    );
    if string {
        let text = source.text(value);
        let start = text.find('"')? + 1;
        let end = text.rfind('"')?;
        let value = text.get(start..end)?;
        return (!value.contains('\\')).then(|| value.to_owned());
    }
    None
}

pub fn scope(source: &Source<'_>, node: Node<'_>) -> Vec<String> {
    let mut scope = Vec::new();
    let mut parent = node.parent();
    while let Some(node) = parent {
        let module = node.node_name() == node!(rust "mod_item");
        let module_name = module.then(|| node.field(field!(rust "name"))).flatten();
        if let Some(name) = module_name {
            scope.push(compact(source.text(name)));
        }
        parent = node.parent();
    }
    scope.reverse();
    scope
}

pub struct UseLeaf<'t> {
    pub node: Node<'t>,
    pub prefix: String,
    pub alias: Option<String>,
}

pub fn use_leaves<'t>(source: &Source<'_>, node: Node<'t>, prefix: &str) -> Vec<UseLeaf<'t>> {
    let comment = node.is_extra();
    if comment {
        return Vec::new();
    }
    match node.node_name() {
        node!(rust "scoped_use_list") => {
            let path = node
                .field(field!(rust "path"))
                .and_then(|n| path_text(source, n))
                .unwrap_or_default();
            let prefix = Prefix(prefix).join(&path);
            node.field(field!(rust "list"))
                .map(|list| use_leaves(source, list, &prefix))
                .unwrap_or_default()
        }
        node!(rust "use_list") => node
            .named_children(&mut node.walk())
            .flat_map(|child| use_leaves(source, child, prefix))
            .collect(),
        node!(rust "use_as_clause") => aliased_leaf(source, node, prefix).into_iter().collect(),
        _ => vec![UseLeaf {
            node,
            prefix: prefix.into(),
            alias: None,
        }],
    }
}

fn aliased_leaf<'t>(source: &Source<'_>, clause: Node<'t>, prefix: &str) -> Option<UseLeaf<'t>> {
    let alias = clause
        .field(field!(rust "alias"))
        .map(|n| compact(source.text(n)));
    let node = clause.field(field!(rust "path"))?;
    Some(UseLeaf {
        node,
        prefix: prefix.into(),
        alias,
    })
}

pub fn leaf_name(leaf: &UseLeaf<'_>, path: &str) -> String {
    let wildcard = leaf.node.node_name() == node!(rust "use_wildcard");
    leaf.alias.clone().unwrap_or_else(|| match wildcard {
        true => "*".into(),
        false => path.rsplit("::").next().unwrap_or("").into(),
    })
}

pub fn opens_generics(token: Node<'_>) -> bool {
    matches!(token.node_name(), node!(rust "<") | node!(rust "<<"))
}

pub enum ScopeKind {
    Module,
    Block,
}

pub fn opened_scope(node: Node<'_>) -> Option<ScopeKind> {
    let module = || {
        let holder = node.parent()?;
        (holder.node_name() == node!(rust "mod_item")).then_some(ScopeKind::Module)
    };
    match node.node_name() {
        node!(rust "source_file") => Some(ScopeKind::Module),
        node!(rust "block") => Some(ScopeKind::Block),
        node!(rust "declaration_list") => module(),
        _ => None,
    }
}

pub fn leaf_end(source: &Source<'_>, leaf: Node<'_>, name: &str) -> PathEnd {
    let mut owners = successors(leaf.parent(), Node::parent);
    let scope = owners.find(|owner| opened_scope(*owner).is_some());
    let written = |names: &BTreeSet<ScopedName>| {
        let name = name.to_owned();
        let scoped = scope.map(|scope| scope.id());
        scoped.is_some_and(|scope| names.contains(&ScopedName { name, scope }))
    };
    let WrittenNames { called, otherwise } = &source.written;
    match written(called) {
        _ if takes_a_module(leaf) => PathEnd::Module,
        true => PathEnd::Name,
        false if written(otherwise) => PathEnd::TypeFirst,
        false => PathEnd::Unwritten,
    }
}

fn takes_a_module(leaf: Node<'_>) -> bool {
    matches!(
        leaf.node_name(),
        node!(rust "use_wildcard") | node!(rust "self")
    )
}

pub fn foreign_items(block: Node<'_>) -> Vec<Node<'_>> {
    let foreign = block.node_name() == node!(rust "foreign_mod_item");
    let body = foreign.then(|| block.field(field!(rust "body"))).flatten();
    let items = body.map(|body| Vec::from_iter(body.named_children(&mut body.walk())));
    items.unwrap_or_default()
}

pub fn variant_names(item: Node<'_>) -> Vec<Node<'_>> {
    let sum = item.node_name() == node!(rust "enum_item");
    let body = sum.then(|| item.field(field!(rust "body"))).flatten();
    let parts = body.map(|body| Vec::from_iter(body.named_children(&mut body.walk())));
    let names = parts.into_iter().flatten();
    let names = names.filter_map(|part| part.field(field!(rust "name")));
    names.collect()
}

pub fn namespace(item: Node<'_>) -> Option<Namespace> {
    match item.node_name() {
        node!(rust "struct_item")
        | node!(rust "enum_item")
        | node!(rust "union_item")
        | node!(rust "type_item")
        | node!(rust "associated_type")
        | node!(rust "trait_item")
        | node!(rust "mod_item")
        | node!(rust "type_parameter") => Some(Namespace::Types),
        node!(rust "function_item")
        | node!(rust "function_signature_item")
        | node!(rust "static_item") => Some(Namespace::Values),
        node!(rust "const_item") | node!(rust "const_parameter") => Some(Namespace::Constants),
        _ => None,
    }
}

// DECISION: D105
pub fn asked_in(word: Node<'_>) -> Namespace {
    let holder = word.parent().map(|holder| holder.node_name());
    let argument = holder == Some(node!(rust "type_arguments"));
    match word.node_name() {
        node!(rust "type_identifier") if argument => Namespace::Arguments,
        node!(rust "type_identifier") => Namespace::Types,
        _ => Namespace::Values,
    }
}

pub fn constructed(item: Node<'_>) -> bool {
    let fields = item.field(field!(rust "body")).map(|body| body.node_name());
    let named_fields = fields == Some(node!(rust "field_declaration_list"));
    item.node_name() == node!(rust "struct_item") && !named_fields
}

pub struct Bounded<'t> {
    pub name: Node<'t>,
    pub bounds: Node<'t>,
}

pub fn bounded_types(owner: Node<'_>) -> Vec<Bounded<'_>> {
    let children = Vec::from_iter(owner.named_children(&mut owner.walk()));
    let lists = children.into_iter().filter(|child| {
        matches!(
            child.node_name(),
            node!(rust "type_parameters") | node!(rust "where_clause")
        )
    });
    let entries = lists.flat_map(|list| Vec::from_iter(list.named_children(&mut list.walk())));
    let bounded = entries.filter_map(|entry| {
        let name = match entry.node_name() {
            node!(rust "where_predicate") => entry.field(field!(rust "left")),
            _ => entry.field(field!(rust "name")),
        };
        let bounds = entry.field(field!(rust "bounds"))?;
        Some(Bounded {
            name: name?,
            bounds,
        })
    });
    bounded.collect()
}

pub struct Import<'t> {
    pub node: Node<'t>,
    pub name: String,
    pub path: String,
    pub only_module: bool,
}

impl Import<'_> {
    pub fn wildcard(&self) -> bool {
        self.name == "*"
    }
}

pub struct NamedCrate {
    pub name: String,
    pub origin: String,
}

pub fn named_crate(source: &Source<'_>, declaration: Node<'_>) -> Option<NamedCrate> {
    let named = |name: Node<'_>| compact(source.text(name));
    let origin = named(declaration.field(field!(rust "name"))?);
    let alias = declaration.field(field!(rust "alias")).map(named);
    Some(NamedCrate {
        name: alias.unwrap_or_else(|| origin.clone()),
        origin,
    })
}

pub fn imports<'t>(source: &Source<'_>, item: Node<'t>) -> Vec<Import<'t>> {
    match item.node_name() {
        node!(rust "use_declaration") => used(source, item),
        node!(rust "extern_crate_declaration") => {
            let named = named_crate(source, item).into_iter();
            let imports = named.map(|NamedCrate { name, origin }| Import {
                node: item,
                name,
                path: match origin.as_str() {
                    "self" => "crate".into(),
                    _ => format!("::{origin}"),
                },
                only_module: true,
            });
            imports.collect()
        }
        _ => Vec::new(),
    }
}

fn used<'t>(source: &Source<'_>, declaration: Node<'t>) -> Vec<Import<'t>> {
    let argument = declaration.field(field!(rust "argument"));
    let leaves = argument.map(|argument| use_leaves(source, argument, ""));
    let imports = leaves.into_iter().flatten().filter_map(|leaf| {
        let path = leaf_path(source, leaf.node, &leaf.prefix)?;
        let name = leaf_name(&leaf, &path);
        let node = leaf.node;
        let only_module = takes_a_module(node);
        Some(Import {
            node,
            name,
            path,
            only_module,
        })
    });
    imports.collect()
}

pub fn leaf_path(source: &Source<'_>, node: Node<'_>, prefix: &str) -> Option<String> {
    let value = path_text(source, node)?;
    let grouped_self = matches!(value.as_str(), "self" | "*") && !prefix.is_empty();
    let path = if grouped_self {
        prefix.into()
    } else {
        Prefix(prefix).join(&value)
    };
    Some(self_path(source, node, path))
}

pub fn self_path(source: &Source<'_>, node: Node<'_>, path: String) -> String {
    let Some(suffix) = path.strip_prefix("Self::") else {
        return path;
    };
    let named = self_type(node).and_then(|named| path_text(source, named));
    named.map_or_else(|| path.clone(), |name| Prefix(&name).join(suffix))
}

pub fn read_from<'t>(source: &Source<'_>, node: Node<'t>) -> Node<'t> {
    let written = compact(source.text(node));
    let own = written.split("::").next() == Some("Self");
    own.then(|| self_type(node)).flatten().unwrap_or(node)
}

fn self_type(node: Node<'_>) -> Option<Node<'_>> {
    let mut parent = node.parent();
    while let Some(owner) = parent {
        let binding = match owner.node_name() {
            node!(rust "impl_item") => owner.field(field!(rust "type")),
            node!(rust "trait_item") => owner.field(field!(rust "name")),
            _ => None,
        };
        let owned = binding.is_some();
        if owned {
            return binding;
        }
        let unrelated_item = matches!(
            owner.node_name(),
            node!(rust "mod_item") | node!(rust "struct_item") | node!(rust "enum_item")
        ) || local_function(owner);
        if unrelated_item {
            break;
        }
        parent = owner.parent();
    }
    None
}

fn local_function(node: Node<'_>) -> bool {
    node.node_name() == node!(rust "function_item")
        && node
            .parent()
            .is_some_and(|owner| owner.node_name() == node!(rust "block"))
}

pub fn path_text(source: &Source<'_>, node: Node<'_>) -> Option<String> {
    match node.node_name() {
        node!(rust "identifier")
        | node!(rust "type_identifier")
        | node!(rust "crate")
        | node!(rust "self")
        | node!(rust "super") => Some(compact(source.text(node))),
        node!(rust "scoped_identifier") | node!(rust "scoped_type_identifier") => {
            let name = path_text(source, node.field(field!(rust "name"))?)?;
            match node.field(field!(rust "path")) {
                Some(path) => Some(Prefix(&path_text(source, path)?).join(&name)),
                None => Some(format!("::{name}")),
            }
        }
        node!(rust "generic_type") => path_text(source, node.field(field!(rust "type"))?),
        node!(rust "use_wildcard") => match node.named_child(0) {
            Some(path) => path_text(source, path),
            None => Some("*".into()),
        },
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub struct Prefix<'a>(pub &'a str);

impl Prefix<'_> {
    pub fn join(self, path: &str) -> String {
        let Self(prefix) = self;
        let empty = prefix.is_empty();
        if empty {
            path.into()
        } else {
            format!("{prefix}::{path}")
        }
    }
}

pub fn module_item(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        let inline_module = parent.node_name() == node!(rust "declaration_list")
            && parent
                .parent()
                .is_some_and(|owner| owner.node_name() == node!(rust "mod_item"));
        parent.node_name() == node!(rust "source_file") || inline_module
    })
}

pub struct Attribute<'t> {
    pub start: Node<'t>,
    pub path: String,
    pub arguments: Option<Node<'t>>,
    pub value: Option<Node<'t>>,
}

impl<'t> Attribute<'t> {
    pub fn written(source: &Source<'_>, item: Node<'t>) -> Option<Self> {
        let attribute = item
            .named_children(&mut item.walk())
            .find(|child| child.node_name() == node!(rust "attribute"))?;
        Self::read(source, &tokens(attribute))
    }

    fn read(source: &Source<'_>, tokens: &[Node<'t>]) -> Option<Self> {
        let after_name = |token: &Node<'_>| {
            matches!(
                token.node_name(),
                node!(rust "token_tree") | node!(rust "=")
            )
        };
        let named = tokens.iter().position(after_name).unwrap_or(tokens.len());
        let (name, rest) = tokens.split_at(named);
        let (arguments, value) = match rest {
            [equals, value] if equals.node_name() == node!(rust "=") => (None, Some(*value)),
            [arguments] => (Some(*arguments), None),
            _ => (None, None),
        };
        Some(Self {
            start: *tokens.first()?,
            path: name
                .iter()
                .map(|token| {
                    path_text(source, *token).unwrap_or_else(|| compact(source.text(*token)))
                })
                .collect(),
            arguments,
            value,
        })
    }

    pub fn applied(self, source: &Source<'_>) -> Vec<Self> {
        let nested = match self.path.as_str() {
            "cfg_attr" => groups(&self).into_iter().skip(1).collect(),
            "unsafe" => groups(&self),
            _ => return vec![self],
        };
        nested
            .into_iter()
            .filter_map(|tokens| Self::read(source, &tokens))
            .flat_map(|attribute| attribute.applied(source))
            .collect()
    }
}

fn tokens(parent: Node<'_>) -> Vec<Node<'_>> {
    parent
        .children(&mut parent.walk())
        .filter(|child| !child.is_extra())
        .collect()
}

pub fn groups<'t>(attribute: &Attribute<'t>) -> Vec<Vec<Node<'t>>> {
    let Some(arguments) = attribute.arguments else {
        return Vec::new();
    };
    let mut groups = vec![Vec::new()];
    for child in tokens(arguments) {
        match child.node_name() {
            node!(rust "(") | node!(rust ")") => {}
            node!(rust ",") => groups.push(Vec::new()),
            _ => {
                if let Some(group) = groups.last_mut() {
                    group.push(child);
                }
            }
        }
    }
    groups
        .into_iter()
        .filter(|group| !group.is_empty())
        .collect()
}
