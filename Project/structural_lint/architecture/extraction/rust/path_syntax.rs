use crate::structural_lint::architecture::extraction::references::{
    PathEnd, ScopedName, Source, WrittenNames,
};
use grammar_names::{Syntax, field, node};
use std::{collections::BTreeSet, iter::successors};
use tree_sitter::Node;

pub(super) fn compact(path: &str) -> String {
    path.split_whitespace()
        .collect::<String>()
        .replace("r#", "")
}

pub(super) fn string_literal(source: &Source<'_>, value: Node<'_>) -> Option<String> {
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

pub(super) fn scope(source: &Source<'_>, node: Node<'_>) -> Vec<String> {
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

pub(super) struct UseLeaf<'t> {
    pub(super) node: Node<'t>,
    pub(super) prefix: String,
    alias: Option<String>,
}

pub(super) fn use_leaves<'t>(
    source: &Source<'_>,
    node: Node<'t>,
    prefix: &str,
) -> Vec<UseLeaf<'t>> {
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

pub(super) fn leaf_name(leaf: &UseLeaf<'_>, path: &str) -> String {
    let wildcard = leaf.node.node_name() == node!(rust "use_wildcard");
    leaf.alias.clone().unwrap_or_else(|| match wildcard {
        true => "*".into(),
        false => path.rsplit("::").next().unwrap_or("").into(),
    })
}

pub(super) fn opens_generics(token: Node<'_>) -> bool {
    matches!(token.node_name(), node!(rust "<") | node!(rust "<<"))
}

pub(super) enum ScopeKind {
    Module,
    Block,
}

pub(super) fn opened_scope(node: Node<'_>) -> Option<ScopeKind> {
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

pub(super) fn leaf_end(source: &Source<'_>, leaf: Node<'_>, name: &str) -> PathEnd {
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

pub(super) struct Import {
    pub(super) name: String,
    pub(super) path: String,
    pub(super) only_module: bool,
}

pub(super) fn imports(source: &Source<'_>, item: Node<'_>) -> Vec<Import> {
    let declaration = item.node_name() == node!(rust "use_declaration");
    let argument = declaration.then(|| item.field(field!(rust "argument")));
    let leaves = argument
        .flatten()
        .map(|argument| use_leaves(source, argument, ""));
    let imports = leaves.into_iter().flatten().filter_map(|leaf| {
        let path = leaf_path(source, leaf.node, &leaf.prefix)?;
        let name = leaf_name(&leaf, &path);
        let only_module = takes_a_module(leaf.node);
        Some(Import {
            name,
            path,
            only_module,
        })
    });
    imports.collect()
}

pub(super) fn leaf_path(source: &Source<'_>, node: Node<'_>, prefix: &str) -> Option<String> {
    let value = path_text(source, node)?;
    let grouped_self = matches!(value.as_str(), "self" | "*") && !prefix.is_empty();
    let path = if grouped_self {
        prefix.into()
    } else {
        Prefix(prefix).join(&value)
    };
    Some(self_path(source, node, path))
}

pub(super) fn names_import(source: &Source<'_>, item: Node<'_>, name: &str) -> bool {
    let imports = imports(source, item);
    let mut names = imports.iter().map(|import| import.name.as_str());
    names.any(|imported| imported == name || imported == "*")
}

pub(super) fn self_path(source: &Source<'_>, node: Node<'_>, path: String) -> String {
    let Some(suffix) = path.strip_prefix("Self::") else {
        return path;
    };
    let mut parent = node.parent();
    while let Some(owner) = parent {
        let binding = match owner.node_name() {
            node!(rust "impl_item") => owner.field(field!(rust "type")),
            node!(rust "trait_item") => owner.field(field!(rust "name")),
            _ => None,
        };
        if let Some(binding) = binding {
            return path_text(source, binding)
                .map(|name| Prefix(&name).join(suffix))
                .unwrap_or(path);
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
    path
}

fn local_function(node: Node<'_>) -> bool {
    node.node_name() == node!(rust "function_item")
        && node
            .parent()
            .is_some_and(|owner| owner.node_name() == node!(rust "block"))
}

pub(super) fn path_text(source: &Source<'_>, node: Node<'_>) -> Option<String> {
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
pub(super) struct Prefix<'a>(pub(super) &'a str);

impl Prefix<'_> {
    pub(super) fn join(self, path: &str) -> String {
        let Self(prefix) = self;
        let empty = prefix.is_empty();
        if empty {
            path.into()
        } else {
            format!("{prefix}::{path}")
        }
    }
}

pub(super) fn module_item(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        let inline_module = parent.node_name() == node!(rust "declaration_list")
            && parent
                .parent()
                .is_some_and(|owner| owner.node_name() == node!(rust "mod_item"));
        parent.node_name() == node!(rust "source_file") || inline_module
    })
}

pub(super) struct Attribute<'t> {
    pub(super) start: Node<'t>,
    pub(super) path: String,
    pub(super) arguments: Option<Node<'t>>,
    pub(super) value: Option<Node<'t>>,
}

impl<'t> Attribute<'t> {
    pub(super) fn written(source: &Source<'_>, item: Node<'t>) -> Option<Self> {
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

    pub(super) fn applied(self, source: &Source<'_>) -> Vec<Self> {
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

pub(super) fn groups<'t>(attribute: &Attribute<'t>) -> Vec<Vec<Node<'t>>> {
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
