// DECISION: D302
use crate::structural_lint::source_parsers;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result};
use grammar_names::{Syntax, field, node};
use std::ops::Range;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

const ENTRY: &str = "mod.rs";

pub(super) enum Contradiction {
    Visibility,
    TypeOpening,
}

impl Contradiction {
    pub fn of(rule: &str) -> Option<Self> {
        match rule {
            "clippy::redundant_pub_crate" => Some(Self::Visibility),
            "unused_imports" => Some(Self::TypeOpening),
            _ => None,
        }
    }
}

pub(super) struct Place {
    pub file: PathBuf,
    pub bytes: Range<usize>,
}

impl Place {
    pub fn shows(&self, contradiction: &Contradiction) -> Result<bool> {
        match contradiction {
            Contradiction::Visibility => self.reaches_the_directory(),
            Contradiction::TypeOpening => self.opens_a_type(),
        }
    }

    fn reaches_the_directory(&self) -> Result<bool> {
        let source = fs::read_to_string(&self.file)?;
        let visibility = source
            .get(self.bytes.clone())
            .with_context(|| format!("a compiler message lies outside {}", self.file.display()))?;
        Ok(visibility == "pub(super)")
    }

    fn opens_a_type(&self) -> Result<bool> {
        let entry = self.file.file_name().is_some_and(|name| name == ENTRY);
        let Some(directory) = entry.then(|| self.file.parent()).flatten() else {
            return Ok(false);
        };
        let source = fs::read_to_string(&self.file)?;
        let tree = source_parsers::parse(&self.file, &source)?.context("no grammar for Rust")?;
        let import = tree
            .root_node()
            .descendant_for_byte_range(self.bytes.start, self.bytes.end)
            .filter(|import| public(*import, &source));
        let path = import.map_or_else(Vec::new, |import| imported(import, &source));
        match path.as_slice() {
            [file, name] | ["self", file, name] => {
                declares_type(&directory.join(format!("{file}.rs")), name)
            }
            _ => Ok(false),
        }
    }
}

fn imported<'s>(import: Node<'_>, source: &'s str) -> Vec<&'s str> {
    let aliased = import.node_name() == node!(rust "use_as_clause");
    let named = match aliased {
        true => import.field(field!(rust "path")),
        false => Some(import),
    };
    let groups = ancestors(import)
        .filter(|node| node.node_name() == node!(rust "scoped_use_list"))
        .filter_map(|group| group.field(field!(rust "path")));
    let mut parts: Vec<&str> = named
        .into_iter()
        .chain(groups)
        .filter_map(|part| source.get(part.byte_range()))
        .collect();
    parts.reverse();
    let segments = parts.into_iter().flat_map(|part| part.split("::"));
    segments.map(|part| plain(part.trim())).collect()
}

fn plain(name: &str) -> &str {
    name.trim_prefix("r#")
}

fn declares_type(file: &Path, name: &str) -> Result<bool> {
    let Some(source) = fs::file(fs::read_to_string(file))? else {
        return Ok(false);
    };
    let tree = source_parsers::parse(file, &source)?.context("no grammar for Rust")?;
    let root = tree.root_node();
    let mut cursor = root.walk();
    let mut names = root
        .named_children(&mut cursor)
        .filter(|item| type_item(*item))
        .filter_map(|item| item.field(field!(rust "name")));
    Ok(names.any(|declared| source.get(declared.byte_range()).map(plain) == Some(name)))
}

fn type_item(item: Node<'_>) -> bool {
    matches!(
        item.node_name(),
        node!(rust "struct_item")
            | node!(rust "enum_item")
            | node!(rust "union_item")
            | node!(rust "type_item")
            | node!(rust "trait_item")
    )
}

fn ancestors(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    std::iter::successors(Some(node), Node::parent)
}

fn public(import: Node<'_>, source: &str) -> bool {
    let declaration =
        ancestors(import).find(|node| node.node_name() == node!(rust "use_declaration"));
    declaration.is_some_and(|declaration| {
        let mut cursor = declaration.walk();
        let mut modifiers = declaration
            .named_children(&mut cursor)
            .filter(|child| child.node_name() == node!(rust "visibility_modifier"));
        modifiers.any(|modifier| source.get(modifier.byte_range()) == Some("pub"))
    })
}
