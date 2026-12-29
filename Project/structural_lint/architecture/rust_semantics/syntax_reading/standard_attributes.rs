use hir_expand::inert_attr_macro::find_builtin_attr_idx;
use intern::Symbol;
use syntax::{AstNode, ast};

const TOOLS: [&str; 6] = [
    "clippy",
    "diagnostic",
    "miri",
    "rust_analyzer",
    "rustdoc",
    "rustfmt",
];
const OF_RUSTFMT: &str = "rustfmt_skip";
const ABOUT_NAMES: [&str; 11] = [
    "cfg",
    "macro_escape",
    "macro_export",
    "macro_use",
    "no_core",
    "no_implicit_prelude",
    "no_std",
    "path",
    "proc_macro",
    "proc_macro_attribute",
    "proc_macro_derive",
];

pub fn is_a_tool(name: &str) -> bool {
    TOOLS.contains(&name)
}

pub fn is_standard(names: &[&str]) -> bool {
    match names {
        [OF_RUSTFMT] => true,
        [only] => find_builtin_attr_idx(&Symbol::intern(only)).is_some(),
        [tool, ..] => is_a_tool(tool),
        [] => false,
    }
}

pub fn tells_of_names(meta: &ast::Meta) -> bool {
    match meta {
        ast::Meta::CfgMeta(_) => true,
        ast::Meta::CfgAttrMeta(applied) => applied.metas().any(|meta| tells_of_names(&meta)),
        ast::Meta::UnsafeMeta(inner) => inner.meta().is_some_and(|meta| tells_of_names(&meta)),
        ast::Meta::KeyValueMeta(meta) => {
            let value = meta.expr().map(|value| value.syntax().kind());
            !value.is_some_and(ast::Literal::can_cast) || is_about_names(meta.path())
        }
        ast::Meta::PathMeta(meta) => is_about_names(meta.path()),
        ast::Meta::TokenTreeMeta(meta) => is_about_names(meta.path()),
    }
}

fn is_about_names(path: Option<ast::Path>) -> bool {
    let segments = path.iter().flat_map(ast::Path::segments);
    let names = segments.filter_map(|segment| segment.name_ref());
    let names = Vec::from_iter(names.map(|name| name.text().to_string()));
    let names = Vec::from_iter(names.iter().map(String::as_str));
    match names.as_slice() {
        [only] if ABOUT_NAMES.contains(only) => true,
        names => !is_standard(names),
    }
}
