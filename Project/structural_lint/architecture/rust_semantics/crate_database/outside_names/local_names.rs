use std::collections::BTreeSet;
use syntax::{
    AstNode, SourceFile,
    ast::{self, HasName},
    match_ast,
};

const ITSELF: &str = "self";

pub(super) fn local_names(file: &SourceFile) -> BTreeSet<String> {
    let nodes = file.syntax().descendants();
    let names = nodes.filter_map(|node| {
        match_ast! {
            match node {
                ast::Module(module) => Some(module.name()?.text().to_string()),
                ast::UseTree(tree) => taken(&tree),
                _ => None,
            }
        }
    });
    names.collect()
}

fn taken(tree: &ast::UseTree) -> Option<String> {
    let around = tree.syntax().ancestors().filter_map(ast::UseTree::cast);
    let mut paths = Vec::from_iter(around.filter_map(|tree| tree.path()));
    paths.reverse();
    let segments = paths.iter().flat_map(|path| path.segments());
    let mut names = Vec::from_iter(segments.map(|segment| segment.syntax().text().to_string()));
    let itself = names.len() > 1 && names.last().is_some_and(|name| name == ITSELF);
    if itself {
        names.pop();
    }
    let takes_many = tree.use_tree_list().is_some() || tree.star_token().is_some();
    let gives_nothing_local = names.len() < 2 || takes_many;
    if gives_nothing_local {
        return None;
    }
    match tree.rename() {
        Some(rename) => Some(rename.name()?.text().to_string()),
        None => names.pop(),
    }
}
