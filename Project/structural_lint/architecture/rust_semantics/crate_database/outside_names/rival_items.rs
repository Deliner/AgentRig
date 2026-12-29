use crate::structural_lint::architecture::rust_semantics::meaning::EDITION;
use hir_def::per_ns::Namespace;
use std::collections::{BTreeSet, HashMap};
use syntax::{
    AstNode, SourceFile,
    ast::{self, HasAttrs, HasName},
};

const IMPORT: &str = "use ";

pub(super) struct Rival {
    pub path: Vec<String>,
    pub spaces: &'static [Namespace],
}

struct Declared {
    name: String,
    spaces: &'static [Namespace],
    conditions: BTreeSet<String>,
}

impl Declared {
    fn of(item: &ast::Item) -> Option<Self> {
        let types: &[Namespace] = &[Namespace::Types];
        let values: &[Namespace] = &[Namespace::Values];
        let (name, spaces) = match item {
            ast::Item::Struct(item) => (item.name(), spaces_of(item)),
            ast::Item::Enum(item) => (item.name(), types),
            ast::Item::Module(item) => (item.name(), types),
            ast::Item::Trait(item) => (item.name(), types),
            ast::Item::TypeAlias(item) => (item.name(), types),
            ast::Item::Union(item) => (item.name(), types),
            ast::Item::Const(item) => (item.name(), values),
            ast::Item::Fn(item) => (item.name(), values),
            ast::Item::Static(item) => (item.name(), values),
            ast::Item::AsmExpr(_)
            | ast::Item::ExternBlock(_)
            | ast::Item::ExternCrate(_)
            | ast::Item::Impl(_)
            | ast::Item::MacroCall(_)
            | ast::Item::MacroDef(_)
            | ast::Item::MacroRules(_)
            | ast::Item::Use(_) => return None,
        };
        Some(Self {
            name: name?.text().to_string(),
            spaces,
            conditions: conditions(item),
        })
    }

    fn stands_beside(&self, conditions: &BTreeSet<String>) -> bool {
        self.conditions.is_subset(conditions) || conditions.is_subset(&self.conditions)
    }
}

pub(super) fn rival_items(file: &SourceFile) -> Vec<Rival> {
    let mut rivals = Vec::new();
    for node in file.syntax().descendants() {
        let items = Vec::from_iter(node.children().filter_map(ast::Item::cast));
        rivals.extend(rivals_among(&items));
        let text = ast::MacroCall::cast(node).and_then(|call| text_inside(&call));
        if let Some(text) = text {
            rivals.extend(rival_items(&SourceFile::parse(&text, EDITION).tree()));
        }
    }
    rivals
}

fn text_inside(call: &ast::MacroCall) -> Option<String> {
    let text = call.token_tree()?.syntax().text().to_string();
    let inside = text.get(1..text.len().checked_sub(1)?)?;
    inside.contains(IMPORT).then(|| inside.to_owned())
}

fn rivals_among(items: &[ast::Item]) -> Vec<Rival> {
    let lines = items.iter().map(|item| item.syntax().clone());
    let lines = Vec::from_iter(lines.filter_map(ast::Use::cast));
    let mut declared: HashMap<String, Vec<Declared>> = HashMap::new();
    let may_have_rivals = !lines.is_empty();
    if may_have_rivals {
        for item in items.iter().filter_map(Declared::of) {
            declared.entry(item.name.clone()).or_default().push(item);
        }
    }
    let rivals = lines.iter().map(|line| rivals_of(line, &declared));
    rivals.flatten().collect()
}

fn rivals_of(line: &ast::Use, declared: &HashMap<String, Vec<Declared>>) -> Vec<Rival> {
    let conditions = conditions(&ast::Item::Use(line.clone()));
    let trees = line.syntax().descendants().filter_map(ast::UseTree::cast);
    let rivals = trees.flat_map(|tree| {
        let path = path_of(&tree);
        let name = given_name(&tree, &path);
        let named = name.and_then(|name| declared.get(&name));
        let rivals = named.into_iter().flatten();
        let rivals = rivals.filter(|item| item.stands_beside(&conditions));
        let rivals = rivals.map(|item| Rival {
            path: path.clone(),
            spaces: item.spaces,
        });
        Vec::from_iter(rivals)
    });
    rivals.collect()
}

fn path_of(tree: &ast::UseTree) -> Vec<String> {
    let around = tree.syntax().ancestors().filter_map(ast::UseTree::cast);
    let mut paths = Vec::from_iter(around.filter_map(|tree| tree.path()));
    paths.reverse();
    let names = paths.iter().flat_map(ast::Path::segments);
    let names = names.filter_map(|segment| segment.name_ref());
    names.map(|name| name.text().to_string()).collect()
}

fn given_name(tree: &ast::UseTree, path: &[String]) -> Option<String> {
    let takes_many = tree.use_tree_list().is_some() || tree.star_token().is_some();
    match tree.rename() {
        _ if takes_many => None,
        Some(rename) => Some(rename.name()?.text().to_string()),
        None => path.last().cloned(),
    }
}

fn spaces_of(item: &ast::Struct) -> &'static [Namespace] {
    match item.field_list() {
        Some(ast::FieldList::RecordFieldList(_)) => &[Namespace::Types],
        Some(ast::FieldList::TupleFieldList(_)) | None => &[Namespace::Types, Namespace::Values],
    }
}

fn conditions(item: &ast::Item) -> BTreeSet<String> {
    let metas = item.attrs().filter_map(|attribute| attribute.meta());
    let conditions = metas.filter_map(|meta| match meta {
        ast::Meta::CfgMeta(meta) => Some(meta.syntax().text().to_string()),
        ast::Meta::CfgAttrMeta(_)
        | ast::Meta::KeyValueMeta(_)
        | ast::Meta::PathMeta(_)
        | ast::Meta::TokenTreeMeta(_)
        | ast::Meta::UnsafeMeta(_) => None,
    });
    conditions.collect()
}
