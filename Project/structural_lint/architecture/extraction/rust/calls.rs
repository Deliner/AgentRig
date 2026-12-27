use super::macro_attributes::marked;
use super::path_syntax::{ScopeKind, compact, imports, opened_scope, opens_generics};
use crate::structural_lint::architecture::extraction::references::{
    CalledName, PropagatedCall, Source,
};
use grammar_names::{Syntax, field, node};
use std::{
    collections::{BTreeSet, HashMap},
    iter::successors,
    ops::Range,
};
use tree_sitter::Node;

struct Scope {
    id: usize,
    start: usize,
    names: BTreeSet<String>,
    module: usize,
    above: Option<usize>,
    beyond: Option<usize>,
}

#[derive(Default)]
struct Scopes {
    opened: Vec<Scope>,
}

impl Scopes {
    fn open(&mut self, source: &Source<'_>, node: Node<'_>, around: usize) -> usize {
        let Some(kind) = opened_scope(node) else {
            return around;
        };
        let items = Vec::from_iter(node.named_children(&mut node.walk()));
        let values = items.iter().flat_map(|item| value_names(source, *item));
        let mut names = BTreeSet::from_iter(values);
        let imports = items.iter().flat_map(|item| imports(source, *item));
        let (wildcards, named): (Vec<_>, Vec<_>) = imports.partition(|import| import.name == "*");
        let named = named.into_iter().filter(|import| !import.only_module);
        names.extend(named.map(|import| import.name));
        let index = self.opened.len();
        let owner = self.opened.get(around).map(|owner| owner.module);
        let (module, above) = match kind {
            ScopeKind::Module => (index, owner),
            ScopeKind::Block => {
                let module = owner.unwrap_or(index);
                (
                    module,
                    self.opened.get(module).and_then(|module| module.above),
                )
            }
        };
        let from_above = wildcards.iter().any(|wildcard| wildcard.path == "super");
        let beyond = match kind {
            _ if from_above => above,
            ScopeKind::Block if wildcards.is_empty() => Some(around),
            ScopeKind::Module | ScopeKind::Block => None,
        };
        self.opened.push(Scope {
            id: node.id(),
            start: node.start_byte(),
            names,
            module,
            above,
            beyond,
        });
        index
    }

    fn giving(&self, scope: usize, name: &str) -> Option<&Scope> {
        let mut scopes = successors(self.opened.get(scope), |scope| {
            self.opened.get(scope.beyond?)
        });
        scopes.find(|scope| scope.names.contains(name))
    }
}

fn value_names(source: &Source<'_>, item: Node<'_>) -> Vec<String> {
    let items = match item.node_name() {
        node!(rust "function_item") | node!(rust "const_item") | node!(rust "static_item") => {
            vec![item]
        }
        node!(rust "struct_item") if constructed(item) => vec![item],
        node!(rust "foreign_mod_item") => {
            let body = item.field(field!(rust "body")).into_iter();
            let items = body.flat_map(|body| Vec::from_iter(body.named_children(&mut body.walk())));
            items.collect()
        }
        _ => Vec::new(),
    };
    let names = items
        .iter()
        .filter_map(|item| item.field(field!(rust "name")));
    names.map(|name| compact(source.text(name))).collect()
}

pub(super) fn constructed(item: Node<'_>) -> bool {
    let fields = item.field(field!(rust "body")).map(|body| body.node_name());
    let named_fields = fields == Some(node!(rust "field_declaration_list"));
    item.node_name() == node!(rust "struct_item") && !named_fields
}

struct Place<'t> {
    node: Node<'t>,
    scope: usize,
}

pub fn called(source: &Source<'_>, root: Node<'_>) -> BTreeSet<CalledName> {
    let mut scopes = Scopes::default();
    let mut called = Vec::new();
    let mut locals = HashMap::<String, Vec<Range<usize>>>::new();
    let mut pending = vec![Place {
        node: root,
        scope: 0,
    }];
    while let Some(Place { node, scope }) = pending.pop() {
        let scope = scopes.open(source, node, scope);
        let children = match node.node_name() {
            node!(rust "attribute_item")
            | node!(rust "inner_attribute_item")
            | node!(rust "token_tree") => Vec::new(),
            _ => Vec::from_iter(node.children(&mut node.walk())),
        };
        let names = match node.node_name() {
            node!(rust "token_tree") => called_in_text(source, node),
            _ => called_in_code(node, &children),
        };
        called.extend(names.into_iter().map(|node| Place { node, scope }));
        for local in bound(node, &children) {
            let name = compact(source.text(local));
            locals.entry(name).or_default().extend(seen(local));
        }
        pending.extend(children.into_iter().map(|node| Place { node, scope }));
    }
    let outer = called.into_iter().filter_map(|Place { node, scope }| {
        let name = compact(source.text(node));
        let giving = scopes.giving(scope, &name)?;
        let places = locals.get(&name).into_iter().flatten();
        let mut places = places.filter(|place| place.contains(&node.start_byte()));
        let local = places.any(|place| !place.contains(&giving.start));
        let scope = giving.id;
        (!local).then_some(CalledName { name, scope })
    });
    outer.collect()
}

fn bound<'t>(node: Node<'t>, children: &[Node<'t>]) -> Vec<Node<'t>> {
    let mut pending: Vec<_> = match node.node_name() {
        node!(rust "let_declaration")
        | node!(rust "let_condition")
        | node!(rust "parameter")
        | node!(rust "for_expression") => node.field(field!(rust "pattern")).into_iter().collect(),
        node!(rust "const_parameter") => node.field(field!(rust "name")).into_iter().collect(),
        node!(rust "match_pattern") => children.first().copied().into_iter().collect(),
        node!(rust "closure_parameters") => children.to_vec(),
        _ => Vec::new(),
    };
    let mut names = Vec::new();
    while let Some(pattern) = pending.pop() {
        let name = matches!(
            pattern.node_name(),
            node!(rust "identifier") | node!(rust "shorthand_field_identifier")
        );
        if name {
            names.push(pattern);
        }
        match pattern.node_name() {
            node!(rust "scoped_identifier") | node!(rust "scoped_type_identifier") => {}
            _ => pending.extend(pattern.children(&mut pattern.walk())),
        }
    }
    names
}

fn seen(local: Node<'_>) -> Option<Range<usize>> {
    let mut start = local.end_byte();
    for owner in successors(local.parent(), Node::parent) {
        match owner.node_name() {
            node!(rust "let_declaration") | node!(rust "let_condition") => {
                start = owner.end_byte();
            }
            node!(rust "for_expression") => {
                let taken = owner.field(field!(rust "value"))?;
                return Some(taken.end_byte()..owner.end_byte());
            }
            node!(rust "parameters") | node!(rust "type_parameters") => {
                return Some(start..owner.parent()?.end_byte());
            }
            node!(rust "block")
            | node!(rust "closure_expression")
            | node!(rust "match_arm")
            | node!(rust "while_expression") => return Some(start..owner.end_byte()),
            node!(rust "if_expression") => {
                let taken = owner.field(field!(rust "consequence"))?;
                return Some(start..taken.end_byte());
            }
            _ => {}
        }
    }
    None
}

fn called_in_code<'t>(node: Node<'t>, children: &[Node<'t>]) -> Vec<Node<'t>> {
    let names = match node.node_name() {
        node!(rust "call_expression") | node!(rust "generic_function") => {
            node.field(field!(rust "function")).into_iter().collect()
        }
        node!(rust "arguments") => children.to_vec(),
        _ => Vec::new(),
    };
    let names = names.into_iter().filter(|name| identifier(*name));
    names.collect()
}

fn called_in_text<'t>(source: &Source<'_>, text: Node<'t>) -> Vec<Node<'t>> {
    let mut called = Vec::new();
    let mut given = BTreeSet::new();
    let mut pending = vec![text];
    while let Some(group) = pending.pop() {
        let skipped = marked(group) || without_code(source, group);
        if skipped {
            continue;
        }
        let children = Vec::from_iter(group.children(&mut group.walk()));
        let tokens = children.iter().filter(|token| !token.is_extra());
        let tokens = Vec::from_iter(tokens.copied());
        for window in tokens.array_windows() {
            let [_, name, _] = window;
            match standing(window) {
                Standing::Called => called.push(*name),
                Standing::Bare => {
                    given.insert(compact(source.text(*name)));
                }
                Standing::Elsewhere => {}
            }
        }
        let groups = tokens.into_iter().filter(|token| token.child_count() > 0);
        pending.extend(groups);
    }
    called.retain(|name| !given.contains(&compact(source.text(*name))));
    called
}

fn without_code(source: &Source<'_>, text: Node<'_>) -> bool {
    let sign = text.prev_sibling();
    let sign = sign.filter(|sign| sign.node_name() == node!(rust "!"));
    let owner = sign.and_then(|sign| sign.prev_sibling());
    let name = owner.and_then(|owner| source.text(owner).rsplit("::").next());
    matches!(name, Some("cfg" | "stringify"))
}

enum Standing {
    Called,
    Bare,
    Elsewhere,
}

fn standing([before, name, after]: &[Node<'_>; 3]) -> Standing {
    let opened = after.child(0).map(|bracket| bracket.node_name());
    let generic = after.next_sibling().is_some_and(opens_generics);
    let word = identifier(*name);
    match (before.node_name(), after.node_name()) {
        _ if !word => Standing::Elsewhere,
        (node!(rust ".") | node!(rust "::"), _) => Standing::Elsewhere,
        (node!(rust "fn") | node!(rust "struct"), _) => Standing::Bare,
        (_, node!(rust "::")) if generic => Standing::Called,
        (_, node!(rust "::")) => Standing::Elsewhere,
        _ if opened == Some(node!(rust "(")) => Standing::Called,
        _ => Standing::Bare,
    }
}

fn identifier(node: Node<'_>) -> bool {
    node.node_name() == node!(rust "identifier")
}

pub(super) fn inspect(source: &mut Source<'_>, call: Node<'_>) {
    let method = call
        .field(field!(rust "function"))
        .filter(|function| function.node_name() == node!(rust "field_expression"))
        .and_then(|function| function.field(field!(rust "field")));
    let Some(method) = method else {
        return;
    };
    let bare = call
        .field(field!(rust "arguments"))
        .is_some_and(|arguments| arguments.named_child_count() == 0);
    let propagated = bare && propagates(source, call);
    if propagated {
        push(source, method);
    }
}

pub(super) fn token(source: &mut Source<'_>, tokens: &[Node<'_>], index: usize) {
    let Some([dot, method, arguments, rest @ ..]) = tokens.get(index..) else {
        return;
    };
    let called =
        dot.node_name() == node!(rust ".") && method.node_name() == node!(rust "identifier");
    let bare = called && compact(source.text(*arguments)) == "()";
    let propagated = bare && token_propagates(source, rest);
    if propagated {
        push(source, *method);
    }
}

fn push(source: &mut Source<'_>, method: Node<'_>) {
    let call = PropagatedCall {
        method: source.text(method).to_owned(),
        line: method.start_position().row + 1,
    };
    source.output.propagated_calls.push(call);
}

fn token_propagates(source: &Source<'_>, rest: &[Node<'_>]) -> bool {
    let tried = rest
        .first()
        .is_some_and(|token| token.node_name() == node!(rust "?"));
    let converted = match rest {
        [dot, converter, arguments, ..] => {
            let mapped = dot.node_name() == node!(rust ".") && source.text(*converter) == "map_err";
            mapped && compact(source.text(*arguments)) == "(Into::into)"
        }
        _ => false,
    };
    tried || converted
}

fn propagates(source: &Source<'_>, call: Node<'_>) -> bool {
    let Some(parent) = call.parent() else {
        return false;
    };
    let tried = parent.node_name() == node!(rust "try_expression");
    if tried {
        return true;
    }
    let receiver = parent.node_name() == node!(rust "field_expression")
        && parent.field(field!(rust "value")) == Some(call);
    let converter = parent
        .field(field!(rust "field"))
        .is_some_and(|field| source.text(field) == "map_err");
    let arguments = parent
        .parent()
        .filter(|outer| receiver && converter && outer.node_name() == node!(rust "call_expression"))
        .and_then(|outer| outer.field(field!(rust "arguments")));
    arguments.is_some_and(|arguments| {
        let mut cursor = arguments.walk();
        let values: Vec<_> = arguments.named_children(&mut cursor).collect();
        matches!(values.as_slice(), [value] if compact(source.text(*value)) == "Into::into")
    })
}
