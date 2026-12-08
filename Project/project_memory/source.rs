// DECISION: D002
use crate::shared::fs_with_context as fs;
use crate::shared::parallel_map::in_parallel;
use anyhow::{Result, ensure};
use grammar_names::{Syntax, field, node};
use std::{
    collections::{BTreeSet, HashMap, HashSet, hash_map::Entry},
    path::{Path, PathBuf},
};
use tree_sitter::Node;

pub struct Source {
    pub comments: HashSet<String>,
    pub functions: HashMap<String, Vec<HashSet<String>>>,
    pub marked: HashMap<String, Vec<String>>,
}
#[derive(Default)]
pub struct Sources {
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
pub fn inspect(path: &Path) -> Result<Option<Source>> {
    let bytes = fs::read(path)?;
    let Ok(source) = String::from_utf8(bytes) else {
        return Ok(None);
    };
    parse(path, &source)
}
pub fn parse(path: &Path, source: &str) -> Result<Option<Source>> {
    let shebang = source.lines().next().unwrap_or("");
    let shell = path.extension().is_none() && shebang.starts_with("#!") && shebang.contains("sh");
    let parse_path = if shell { Path::new("source.sh") } else { path };
    let Some(tree) = crate::shared::source_parsers::parse(parse_path, source)? else {
        return Ok(None);
    };
    ensure!(
        !tree.root_node().has_error(),
        "cannot inspect markers in malformed source {}",
        path.display()
    );
    let mut result = Source {
        comments: HashSet::new(),
        functions: HashMap::new(),
        marked: HashMap::new(),
    };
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
    // DECISION: D215
    fn function(&mut self, node: Node<'_>, source: &str) {
        let Some(name) = node.field(field!(rust python "name")) else {
            return;
        };
        let markers = preceding_markers(node, source);
        let text = source.get(node.byte_range()).unwrap_or_default();
        let ids: BTreeSet<&str> = markers
            .iter()
            .filter_map(|marker| crate::shared::source_parsers::reference(marker))
            .collect();
        for id in ids {
            self.marked
                .entry(id.to_owned())
                .or_default()
                .push(text.to_owned());
        }
        self.functions
            .entry(qualified_name(name, source))
            .or_default()
            .push(markers);
    }

    pub fn marked_function(&self, id: &str, named: impl Fn(&str) -> bool) -> bool {
        let mut matching = self
            .functions
            .iter()
            .filter(|(name, _)| named(name))
            .flat_map(|(_, functions)| functions);
        let marked = matching.next().is_some_and(|function| {
            function.contains(&format!("# INVARIANT: {id}"))
                || function.contains(&format!("// INVARIANT: {id}"))
        });
        let unique = matching.next().is_none();
        marked && unique
    }
    pub fn references(&self) -> impl Iterator<Item = &str> {
        self.comments
            .iter()
            .filter_map(|comment| crate::shared::source_parsers::reference(comment))
    }
    pub fn marker(&self, id: &str) -> bool {
        self.references().any(|reference| reference == id)
    }
}

#[derive(Clone, Copy)]
pub struct Invariant<'a> {
    pub id: &'a str,
    pub function: &'a str,
}

fn preceding_markers(mut node: Node<'_>, source: &str) -> HashSet<String> {
    let mut markers = HashSet::new();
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
            match previous.node_name() {
                node!(python "comment") | node!(rust "line_comment") => {
                    markers.extend(
                        source
                            .get(previous.byte_range())
                            .map(|comment| comment.trim().to_owned()),
                    );
                }
                node!(rust "attribute_item") => {}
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
    markers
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
