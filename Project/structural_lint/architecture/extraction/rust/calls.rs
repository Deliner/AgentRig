use super::macro_text::{FileTexts, Held, MadeHere, TextWord, Way};
use super::prelude::{self, Opened};
use super::syntax::{
    Import, ScopeKind, asked_in, compact, constructed, foreign_items, imports, opened_scope, scope,
};
use crate::structural_lint::architecture::extraction::references::{
    BareName, BlockNames, PropagatedCall, ScopedName, Source, WrittenNames,
};
use grammar_names::{Syntax, field, node};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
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
        let Listed { names, wildcards } = Listed::in_scope(source, node);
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
            ScopeKind::Block => Some(around),
            ScopeKind::Module => None,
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

    // DECISION: D105
    fn giving(&self, scope: usize, name: &str) -> Option<&Scope> {
        let mut scopes = successors(self.opened.get(scope), |scope| {
            self.opened.get(scope.beyond?)
        });
        scopes.find(|scope| scope.names.contains(name))
    }
}

struct Listed<'t> {
    names: BTreeSet<String>,
    wildcards: Vec<Import<'t>>,
}

impl<'t> Listed<'t> {
    fn in_scope(source: &Source<'_>, node: Node<'t>) -> Self {
        let items = Vec::from_iter(node.named_children(&mut node.walk()));
        let values = items.iter().flat_map(|item| value_names(source, *item));
        let mut names = BTreeSet::from_iter(values);
        let imports = items.iter().flat_map(|item| imports(source, *item));
        let (wildcards, named): (Vec<_>, Vec<_>) = imports.partition(Import::wildcard);
        let named = named.into_iter().filter(|import| !import.only_module);
        names.extend(named.map(|import| import.name));
        Self { names, wildcards }
    }
}

fn value_names(source: &Source<'_>, item: Node<'_>) -> Vec<String> {
    let valued = match item.node_name() {
        node!(rust "function_item") | node!(rust "const_item") | node!(rust "static_item") => true,
        _ => constructed(item),
    };
    let own = valued.then_some(item).into_iter();
    let items = own.chain(foreign_items(item));
    let names = items.filter_map(|item| item.field(field!(rust "name")));
    names.map(|name| compact(source.text(name))).collect()
}

struct Place<'t> {
    node: Node<'t>,
    scope: usize,
}

struct Word<'t> {
    node: Node<'t>,
    scope: usize,
    way: Way,
    text: Option<Held>,
}

#[derive(Default)]
struct Ranges {
    places: HashMap<String, Vec<Range<usize>>>,
}

impl Ranges {
    fn add(&mut self, name: String, seen: Option<Range<usize>>) {
        self.places.entry(name).or_default().extend(seen);
    }

    fn around(&self, name: &str, word: Node<'_>) -> impl Iterator<Item = &Range<usize>> {
        let places = self.places.get(name).into_iter().flatten();
        places.filter(move |place| place.contains(&word.start_byte()))
    }
}

#[derive(Default)]
struct Reading<'t> {
    scopes: Scopes,
    words: Vec<Word<'t>>,
    locals: Ranges,
    texts: FileTexts,
    patterns: HashSet<usize>,
}

impl<'t> Reading<'t> {
    fn read(&mut self, source: &Source<'_>, root: Node<'t>, sought: &BTreeSet<String>) {
        let mut pending = vec![Place {
            node: root,
            scope: 0,
        }];
        while let Some(Place { node, scope }) = pending.pop() {
            let scope = self.scopes.open(source, node, scope);
            let children = match node.node_name() {
                node!(rust "attribute_item")
                | node!(rust "inner_attribute_item")
                | node!(rust "use_declaration")
                | node!(rust "token_tree") => Vec::new(),
                _ => Vec::from_iter(node.children(&mut node.walk())),
            };
            let place = Place { node, scope };
            self.words.extend(words_in_code(&place, &children));
            self.read_text(source, &place, sought);
            for local in bound(source, node, &children) {
                let name = compact(source.text(local));
                self.locals.add(name, seen(local));
                self.patterns.insert(local.id());
            }
            pending.extend(children.into_iter().map(|node| Place { node, scope }));
        }
        for MadeHere { name, seen } in self.texts.values_made() {
            self.locals.add(name, Some(seen));
        }
    }

    // DECISION: D105
    fn read_text(&mut self, source: &Source<'_>, place: &Place<'t>, sought: &BTreeSet<String>) {
        let Place { node, scope } = *place;
        let scopes = &self.scopes;
        let wanted = |name: &str| sought.contains(name) || scopes.giving(scope, name).is_some();
        let words = self.texts.read(source, node, &wanted).into_iter();
        self.words
            .extend(words.map(|TextWord { node, way, held }| Word {
                node,
                scope,
                way,
                text: Some(held),
            }));
    }

    fn given(&self, name: &str, word: &Word<'_>) -> Option<usize> {
        let giving = self.scopes.giving(word.scope, name)?;
        let mut places = self.locals.around(name, word.node);
        let nearer = places.any(|place| !place.contains(&giving.start));
        let local = nearer && word.names_a_value();
        (!local).then_some(giving.id)
    }

    fn bare(&self, source: &Source<'_>, word: &Word<'_>) -> Option<BareName> {
        let node = word.node;
        let name = compact(source.text(node));
        let alone = !self.patterns.contains(&node.id()) && word.alone();
        let places = self.locals.around(&name, node);
        let latest = places.map(|place| place.start).max();
        let local = latest.and_then(|start| identifier(node).then_some(start));
        let calls = |owner: Node<'_>| self.texts.listed_in(owner, &name);
        let opened = alone.then(|| prelude::opened(source, node, local, calls))?;
        let known = opened.bound && opened.blocks.is_empty();
        let Opened { blocks, bound } = (!known).then_some(opened)?;
        let text = word.text.into_iter();
        let within = text
            .clone()
            .flat_map(|held| self.texts.holding(held, &name));
        let within = Vec::from_iter(within);
        let in_text = text.flat_map(|held| self.texts.around(held, &name));
        let blocks: Vec<BlockNames> = in_text.chain(blocks).collect();
        Some(BareName {
            name,
            namespace: asked_in(node),
            scope: scope(source, node),
            at: node.start_byte(),
            within,
            blocks,
            bound,
            line: node.start_position().row + 1,
        })
    }
}

impl Word<'_> {
    fn alone(&self) -> bool {
        let Some(owner) = self.node.parent() else {
            return false;
        };
        let built = owner.node_name() == node!(rust "struct_expression");
        let declared = !built && owner.field(field!(rust "name")) == Some(self.node);
        let read = match (self.text, self.way) {
            (Some(_), Way::Called) => true,
            (Some(_), Way::Otherwise) => false,
            (None, _) => !matches!(
                owner.node_name(),
                node!(rust "token_tree_pattern")
                    | node!(rust "token_repetition_pattern")
                    | node!(rust "macro_invocation")
                    | node!(rust "lifetime")
                    | node!(rust "label")
            ),
        };
        read && !declared && !self.entered()
    }

    fn entered(&self) -> bool {
        let owners = successors(Some(self.node), |node| node.parent().filter(generic));
        let whole = owners.last().unwrap_or(self.node);
        let path = whole
            .parent()
            .and_then(|holder| holder.field(field!(rust "path")));
        path == Some(whole)
    }

    fn names_a_value(&self) -> bool {
        identifier(self.node) && !self.entered()
    }
}

fn generic(owner: &Node<'_>) -> bool {
    owner.node_name() == node!(rust "generic_type")
}

pub fn read_names(source: &mut Source<'_>, root: Node<'_>, sought: &BTreeSet<String>) {
    let mut reading = Reading::default();
    reading.read(source, root, sought);
    let words = reading.words.iter();
    let words = words.filter(|word| sought.contains(&compact(source.text(word.node))));
    let bare = Vec::from_iter(words.filter_map(|word| reading.bare(source, word)));
    source.output.bare_names = bare;
    source.written = written_names(source, &reading);
    reading.texts.recorded(&mut source.output);
}

fn written_names(source: &Source<'_>, reading: &Reading<'_>) -> WrittenNames {
    let mut written = WrittenNames::default();
    for word in &reading.words {
        let name = source.text(word.node).trim_start_matches("r#");
        let Some(scope) = reading.given(name, word) else {
            continue;
        };
        let name = name.to_owned();
        let names = match word.way {
            Way::Called => &mut written.called,
            Way::Otherwise => &mut written.otherwise,
        };
        names.insert(ScopedName { name, scope });
    }
    written
}

fn bound<'t>(source: &Source<'_>, node: Node<'t>, children: &[Node<'t>]) -> Vec<Node<'t>> {
    let mut pending: Vec<_> = match node.node_name() {
        node!(rust "let_declaration")
        | node!(rust "let_condition")
        | node!(rust "parameter")
        | node!(rust "for_expression") => node.field(field!(rust "pattern")).into_iter().collect(),
        node!(rust "const_parameter") => return Vec::from_iter(node.field(field!(rust "name"))),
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
        let constant = source.text(pattern).starts_with(char::is_uppercase);
        let fresh = name && !constant;
        if fresh {
            names.push(pattern);
        }
        let constructor = pattern.field(field!(rust "type"));
        let parts = Vec::from_iter(pattern.children(&mut pattern.walk()));
        match pattern.node_name() {
            node!(rust "scoped_identifier")
            | node!(rust "scoped_type_identifier")
            | node!(rust "range_pattern") => {}
            _ => pending.extend(parts.into_iter().filter(|part| Some(*part) != constructor)),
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

fn words_in_code<'t>(place: &Place<'t>, children: &[Node<'t>]) -> Vec<Word<'t>> {
    let Place { node, scope } = *place;
    let field = match node.node_name() {
        node!(rust "scoped_identifier") | node!(rust "scoped_type_identifier") => {
            node.field(field!(rust "name"))
        }
        node!(rust "call_expression") | node!(rust "generic_function") => {
            node.field(field!(rust "function"))
        }
        _ => None,
    };
    let words = children.iter().filter_map(|child| {
        let named = field == Some(*child);
        let way = match node.node_name() {
            _ if !word(*child) => None,
            node!(rust "scoped_identifier") | node!(rust "scoped_type_identifier") if named => None,
            node!(rust "call_expression") | node!(rust "generic_function") if named => {
                Some(Way::Called)
            }
            node!(rust "arguments") => Some(Way::Called),
            _ => Some(Way::Otherwise),
        };
        let node = *child;
        way.map(|way| Word {
            node,
            scope,
            way,
            text: None,
        })
    });
    words.collect()
}

fn identifier(node: Node<'_>) -> bool {
    node.node_name() == node!(rust "identifier")
}

fn word(node: Node<'_>) -> bool {
    identifier(node) || node.node_name() == node!(rust "type_identifier")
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
