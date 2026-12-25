use crate::structural_lint::source_parsers;
use crate::system_access::fs_with_context as fs;
use crate::system_access::parallel_map::in_parallel;
use anyhow::{Result, ensure};
use grammar_names::{Syntax, field, node};
use std::{
    collections::{BTreeSet, HashMap, HashSet, hash_map::Entry},
    path::{Path, PathBuf},
};
use tree_sitter::Node;

pub(super) struct Source {
    comments: HashSet<String>,
    functions: HashMap<String, Vec<Function>>,
}
#[derive(Default)]
pub(super) struct Function {
    markers: HashSet<String>,
    attributes: Vec<String>,
}
impl Function {
    fn carries(&self, id: &str) -> bool {
        ["#", "//"]
            .into_iter()
            .any(|comment| self.markers.contains(&format!("{comment} INVARIANT: {id}")))
    }
    pub fn tests(&self) -> bool {
        self.attributes.iter().any(|attribute| {
            let path = attribute.trim_prefix("#[").split(['(', '=', ']']).next();
            let name = path.and_then(|path| path.rsplit("::").next());
            name.is_some_and(|name| name.contains("test"))
        })
    }
}
#[derive(Default)]
pub(super) struct Sources {
    parsed: HashMap<PathBuf, Option<Source>>,
}
impl Sources {
    pub fn prepare(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> Result<()> {
        let pending: Vec<PathBuf> = paths
            .into_iter()
            .filter(|path| !self.parsed.contains_key(path))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let inspected = in_parallel(&pending, |path| inspect(path))?;
        for (path, inspected) in pending.into_iter().zip(inspected) {
            if let Ok(source) = inspected {
                self.parsed.insert(path, source);
            }
        }
        Ok(())
    }
    pub fn inspect(&mut self, path: &Path) -> Result<Option<&Source>> {
        let parsed = match self.parsed.entry(path.to_owned()) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(inspect(path)?),
        };
        Ok(parsed.as_ref())
    }
}
fn inspect(path: &Path) -> Result<Option<Source>> {
    let bytes = fs::read(path)?;
    let Ok(source) = String::from_utf8(bytes) else {
        return Ok(None);
    };
    parse(path, &source)
}
fn parse(path: &Path, source: &str) -> Result<Option<Source>> {
    let mut result = Source {
        comments: HashSet::new(),
        functions: HashMap::new(),
    };
    let Some(tree) = source_parsers::parse(source_parsers::grammar_path(path, source), source)?
    else {
        let found = source_parsers::comments(path, source)?;
        result
            .comments
            .extend(found.iter().map(|comment| comment.text.to_owned()));
        return Ok((!result.comments.is_empty()).then_some(result));
    };
    ensure!(
        !tree.root_node().has_error(),
        "cannot inspect markers in malformed source {}",
        path.display()
    );
    let mut nodes = vec![tree.root_node()];
    while let Some(node) = nodes.pop() {
        result.visit(node, source);
        let mut cursor = node.walk();
        nodes.extend(node.named_children(&mut cursor));
    }
    Ok(Some(result))
}
impl Source {
    fn visit(&mut self, node: Node<'_>, source: &str) {
        match node.node_name() {
            node!(python "comment") | node!(rust "line_comment") => {
                self.comments.extend(
                    source
                        .get(node.byte_range())
                        .map(|comment| comment.trim().to_owned()),
                );
            }
            node!(python "function_definition")
            | node!(rust "function_item")
            | node!(rust "function_signature_item") => {
                self.function(node, source);
            }
            _ => {}
        }
    }
    fn function(&mut self, node: Node<'_>, source: &str) {
        let Some(name) = node.field(field!(rust python "name")) else {
            return;
        };
        self.functions
            .entry(qualified_name(name, source))
            .or_default()
            .push(preceding(node, source));
    }

    fn matching(&self, named: impl Fn(&str) -> bool) -> impl Iterator<Item = &Function> {
        self.functions
            .iter()
            .filter(move |(name, _)| named(name))
            .flat_map(|(_, functions)| functions)
    }

    pub fn has_test(&self, named: impl Fn(&str) -> bool) -> bool {
        self.matching(named).any(Function::tests)
    }

    pub fn marked_function(&self, id: &str, named: impl Fn(&str) -> bool) -> Option<&Function> {
        let mut matching = self.matching(named);
        let function = matching.next()?;
        let unique = matching.next().is_none();
        let marked = unique && function.carries(id);
        marked.then_some(function)
    }
    pub fn references(&self) -> impl Iterator<Item = &str> {
        self.comments
            .iter()
            .filter_map(|comment| source_parsers::reference(comment))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Invariant<'a> {
    pub id: &'a str,
    pub function: &'a str,
}

fn preceding(mut node: Node<'_>, source: &str) -> Function {
    let mut function = Function::default();
    loop {
        let original = node;
        'siblings: while let Some(previous) = node.prev_named_sibling() {
            let adjacent = source
                .get(previous.end_byte()..node.start_byte())
                .is_some_and(|gap| gap.trim().is_empty());
            let separated = !adjacent;
            if separated {
                break 'siblings;
            }
            let text = source.get(previous.byte_range());
            let text = text.map(|text| text.trim().to_owned());
            match previous.node_name() {
                node!(python "comment") | node!(rust "line_comment") => {
                    function.markers.extend(text);
                }
                node!(rust "attribute_item") => function.attributes.extend(text),
                _ => break 'siblings,
            }
            node = previous;
        }
        let Some(parent) = original
            .parent()
            .filter(|p| p.node_name() == node!(python "decorated_definition"))
        else {
            break;
        };
        node = parent;
    }
    function
}

fn qualified_name(name: Node<'_>, source: &str) -> String {
    let mut parts: Vec<&str> = source.get(name.byte_range()).into_iter().collect();
    let mut parent = name.parent().and_then(|item| item.parent());
    while let Some(node) = parent {
        let scope = matches!(
            node.node_name(),
            node!(rust "mod_item")
                | node!(python "class_definition")
                | node!(python "function_definition")
                | node!(rust "function_item")
        );
        if let Some(name) = scope
            .then(|| node.field(field!(rust python "name")))
            .flatten()
        {
            parts.extend(source.get(name.byte_range()));
        }
        parent = node.parent();
    }
    parts.reverse();
    parts.join("::")
}
