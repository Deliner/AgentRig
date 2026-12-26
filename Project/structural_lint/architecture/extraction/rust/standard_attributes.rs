use grammar_names::{Syntax, node};
use tree_sitter::Node;

const NAMES: &[&str] = &[
    "allow",
    "automatically_derived",
    "cold",
    "collapse_debuginfo",
    "crate_name",
    "crate_type",
    "debugger_visualizer",
    "deny",
    "deprecated",
    "doc",
    "expect",
    "export_name",
    "feature",
    "forbid",
    "global_allocator",
    "ignore",
    "inline",
    "instruction_set",
    "link",
    "link_name",
    "link_ordinal",
    "link_section",
    "macro_export",
    "macro_use",
    "must_use",
    "naked",
    "no_builtins",
    "no_implicit_prelude",
    "no_link",
    "no_main",
    "no_mangle",
    "no_std",
    "non_exhaustive",
    "panic_handler",
    "proc_macro",
    "proc_macro_attribute",
    "proc_macro_derive",
    "recursion_limit",
    "repr",
    "should_panic",
    "target_feature",
    "test",
    "track_caller",
    "type_length_limit",
    "used",
    "warn",
    "windows_subsystem",
];
const TOOLS: [&str; 3] = ["clippy::", "diagnostic::", "rustfmt::"];

pub(super) fn standard(path: &str) -> bool {
    NAMES.contains(&path) || of_tool(path)
}

pub(super) fn tool_name(token: Node<'_>, path: &str) -> bool {
    let mut trees = std::iter::successors(token.parent(), |tree| tree.parent());
    of_tool(path) && trees.any(attribute)
}

fn of_tool(path: &str) -> bool {
    TOOLS.iter().any(|tool| path.starts_with(tool))
}

fn attribute(tree: Node<'_>) -> bool {
    let bracketed = tree
        .child(0)
        .is_some_and(|open| open.node_name() == node!(rust "["));
    let mark = tree
        .prev_sibling()
        .filter(|sign| sign.node_name() == node!(rust "!"))
        .unwrap_or(tree);
    let marked = mark
        .prev_sibling()
        .is_some_and(|sign| sign.node_name() == node!(rust "#"));
    bracketed && marked
}
