use super::attributes::attributed;
use super::cfg_flags::{cfg_marker, cfg_requires};
use super::code::{Code, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D115
pub fn in_debug_only_context(node: Node<'_>, source: Code<'_>) -> bool {
    let mut current = node;
    loop {
        let gated = attributed(current, source, debug_marker) || debug_branch(current, source);
        if gated {
            return true;
        }
        let Some(parent) = current.parent() else {
            return false;
        };
        current = parent;
    }
}
fn debug_branch(block: Node<'_>, source: Code<'_>) -> bool {
    let Some(branch) = block.parent() else {
        return false;
    };
    let Some(condition) = branch.field(field!(rust "condition")) else {
        return false;
    };
    let consequence = branch.node_name() == node!(rust "if_expression")
        && branch.field(field!(rust "consequence")) == Some(block);
    let cfg = consequence
        && condition.node_name() == node!(rust "macro_invocation")
        && condition
            .field(field!(rust "macro"))
            .is_some_and(|path| text(path, source) == "cfg");
    cfg && condition
        .named_children(&mut condition.walk())
        .find(|child| child.node_name() == node!(rust "token_tree"))
        .is_some_and(|tree| cfg_requires(tree, source, "debug_assertions"))
}
fn debug_marker(node: Node<'_>, source: Code<'_>) -> bool {
    cfg_marker(node, source, "debug_assertions")
}
