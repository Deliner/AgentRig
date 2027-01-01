use cfg::{CfgAtom, CfgExpr, CfgOptions};
use intern::sym;
use syntax::{AstNode, SyntaxNode, ast};

const TESTING: [&str; 3] = ["bench", "test", "test_case"];
const PATH: &str = "path";

pub fn attributes_of(node: &SyntaxNode) -> Vec<ast::Attr> {
    node.children().filter_map(ast::Attr::cast).collect()
}

pub fn applied_attributes(
    build: &CfgOptions,
    attributes: impl Iterator<Item = ast::Attr>,
) -> Vec<ast::Meta> {
    let waiting = attributes.filter_map(|attribute| attribute.meta());
    let mut waiting = Vec::from_iter(waiting);
    let mut applied = Vec::new();
    while let Some(meta) = waiting.pop() {
        match meta {
            ast::Meta::UnsafeMeta(inner) => waiting.extend(inner.meta()),
            ast::Meta::CfgAttrMeta(inner)
                if holds(build, inner.cfg_predicate().map(CfgExpr::parse_from_ast)) =>
            {
                waiting.extend(inner.metas());
            }
            ast::Meta::CfgAttrMeta(_) => {}
            ast::Meta::CfgMeta(_)
            | ast::Meta::KeyValueMeta(_)
            | ast::Meta::PathMeta(_)
            | ast::Meta::TokenTreeMeta(_) => applied.push(meta),
        }
    }
    applied.reverse();
    applied
}

pub fn applies(applied: &[ast::Meta], names: &[&str]) -> bool {
    applied.iter().any(|meta| {
        let path = match meta {
            ast::Meta::PathMeta(meta) => meta.path(),
            ast::Meta::TokenTreeMeta(meta) => meta.path(),
            ast::Meta::CfgAttrMeta(_)
            | ast::Meta::CfgMeta(_)
            | ast::Meta::KeyValueMeta(_)
            | ast::Meta::UnsafeMeta(_) => None,
        };
        path.is_some_and(|path| names.iter().any(|name| path.syntax().text() == *name))
    })
}

pub fn is_built(build: &CfgOptions, applied: &[ast::Meta]) -> bool {
    applied.iter().all(|meta| holds(build, condition_of(meta)))
}

pub fn condition_of(meta: &ast::Meta) -> Option<CfgExpr> {
    match meta {
        ast::Meta::CfgMeta(meta) => meta.cfg_predicate().map(CfgExpr::parse_from_ast),
        ast::Meta::PathMeta(meta) => {
            let tests = TESTING.iter().any(|name| meta.syntax().text() == *name);
            tests.then(|| CfgExpr::Atom(CfgAtom::Flag(sym::test)))
        }
        ast::Meta::CfgAttrMeta(_)
        | ast::Meta::KeyValueMeta(_)
        | ast::Meta::TokenTreeMeta(_)
        | ast::Meta::UnsafeMeta(_) => None,
    }
}

pub fn names_a_file(meta: &ast::Meta) -> bool {
    match meta {
        ast::Meta::KeyValueMeta(meta) => {
            let path = meta.path();
            path.is_some_and(|path| path.syntax().text() == PATH)
        }
        ast::Meta::CfgAttrMeta(_)
        | ast::Meta::CfgMeta(_)
        | ast::Meta::PathMeta(_)
        | ast::Meta::TokenTreeMeta(_)
        | ast::Meta::UnsafeMeta(_) => false,
    }
}

fn holds(build: &CfgOptions, condition: Option<CfgExpr>) -> bool {
    condition.is_none_or(|condition| build.check(&condition) != Some(false))
}
