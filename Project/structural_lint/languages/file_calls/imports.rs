use super::handle_binding::is_local;
use crate::structural_lint::source_reading::{Code, descendants, last_segment, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const CRATE_ROOTS: [&str; 2] = ["lib.rs", "main.rs"];

pub struct Item<'a> {
    pub module: &'a str,
    pub name: &'a str,
}

enum Origin<'tree> {
    Wanted,
    Foreign,
    Above(Node<'tree>),
}

pub fn imports(node: Node<'_>, item: &Item<'_>, source: Code<'_>) -> bool {
    let local = is_local(node, source);
    if local {
        return false;
    }
    let mut inside = node;
    let mut opened = None;
    while let Some(scope) = inside.parent() {
        match origin(scope, item, source) {
            Some(Origin::Wanted) => return true,
            Some(Origin::Foreign) => return false,
            Some(Origin::Above(module)) => {
                inside = module;
                opened = None;
                continue;
            }
            None => {}
        }
        opened = opened.or_else(|| glob(scope, source));
        inside = scope;
        let border = scope.node_name() == node!(rust "mod_item");
        if border {
            let Some(module) = opened.take() else {
                return false;
            };
            inside = module;
        }
    }
    false
}

fn origin<'a>(scope: Node<'a>, item: &Item<'_>, source: Code<'_>) -> Option<Origin<'a>> {
    let line = uses(scope)
        .into_iter()
        .flat_map(descendants)
        .find(|part| text(*part, source) == item.name && binds(*part));
    let Some(name) = line else {
        return defines(scope, item.name, source).then_some(Origin::Foreign);
    };
    let path = prefix(name)?;
    let above = module_above(scope, path, source);
    let wanted = last_segment(path, source) == item.module && !renamed(name);
    Some(match above {
        Some(module) => Origin::Above(module),
        None if wanted => Origin::Wanted,
        None => Origin::Foreign,
    })
}

fn uses(scope: Node<'_>) -> Vec<Node<'_>> {
    values(scope)
        .into_iter()
        .filter(|item| item.node_name() == node!(rust "use_declaration"))
        .collect()
}

fn binds(part: Node<'_>) -> bool {
    let named = part.node_name() == node!(rust "identifier");
    let whole = part
        .parent()
        .filter(|parent| parent.field(field!(rust "name")) == Some(part))
        .unwrap_or(part);
    let last = whole
        .parent()
        .is_some_and(|outer| outer.field(field!(rust "path")) != Some(whole));
    named && last
}

fn renamed(name: Node<'_>) -> bool {
    name.parent()
        .is_some_and(|parent| parent.field(field!(rust "alias")) == Some(name))
}

fn defines(scope: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let methods = scope.parent().is_some_and(|owner| {
        [node!(rust "impl_item"), node!(rust "trait_item")].contains(&owner.node_name())
    });
    let own = values(scope).into_iter().any(|item| {
        item.node_name() == node!(rust "function_item")
            && item
                .field(field!(rust "name"))
                .is_some_and(|defined| text(defined, source) == name)
    });
    own && !methods
}

fn glob<'a>(scope: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    uses(scope)
        .into_iter()
        .flat_map(descendants)
        .filter(|part| part.node_name() == node!(rust "use_wildcard"))
        .find_map(|wildcard| {
            let path = wildcard.named_child(0).or_else(|| prefix(wildcard))?;
            module_above(scope, path, source)
        })
}

fn module_above<'a>(scope: Node<'a>, path: Node<'_>, source: Code<'_>) -> Option<Node<'a>> {
    let path = text(path, source);
    let mut modules = std::iter::successors(Some(scope), |inner| inner.parent())
        .filter(|outer| outer.node_name() == node!(rust "mod_item"));
    let climbs = path.split("::").all(|step| step.trim() == "super");
    if climbs {
        return modules.nth(path.matches("::").count());
    }
    let file = source.path().file_name();
    let root = CRATE_ROOTS.iter().any(|root| file == Some(root.as_ref()));
    let from_root = root && path == "crate";
    from_root.then(|| modules.last()).flatten()
}

fn prefix(name: Node<'_>) -> Option<Node<'_>> {
    let parent = name.parent()?;
    let path = match parent.node_name() {
        node!(rust "scoped_identifier") | node!(rust "use_as_clause") => {
            parent.field(field!(rust "path"))
        }
        node!(rust "use_list") => parent.parent()?.field(field!(rust "path")),
        _ => None,
    };
    path.filter(|path| *path != name)
}
