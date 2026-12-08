mod async_code;
mod attributes;
mod cfg_flags;
mod code;
mod debug_code;
mod foreign_trait;
mod path_names;
mod project;
mod test_code;

pub use async_code::{in_async_context, scope_boundary};
pub use attributes::{attribute_path, attributed, derives, listed};
pub use cfg_flags::cfg_excludes;
pub use code::{Code, descendants, sole, text, values};
pub use debug_code::in_debug_only_context;
pub use foreign_trait::{extern_member, foreign_signature};
use grammar_names::{Syntax, field, node};
pub use path_names::{last_segment, plain_name, type_name};
pub use project::{Imported, Project, PythonImport, Source};
pub use test_code::{in_test_context, test_marker};
use tree_sitter::Node;

// DECISION: D224
pub const ENTRY_FILES: [&str; 3] = ["mod.rs", "lib.rs", "main.rs"];

pub fn trait_impl_member(item: Node<'_>) -> bool {
    item.parent()
        .and_then(|list| list.parent())
        .is_some_and(|owner| {
            owner.node_name() == node!(rust "impl_item")
                && owner.field(field!(rust "trait")).is_some()
        })
}
pub fn zero_literal(node: Node<'_>, source: Code<'_>) -> bool {
    let value = text(node, source);
    let digits = match node.node_name() {
        node!(rust "integer_literal") => {
            let radix = ["0x", "0o", "0b"]
                .into_iter()
                .find_map(|prefix| value.strip_prefix(prefix));
            radix.unwrap_or(value).split(['u', 'i']).next()
        }
        node!(rust "float_literal") => value.split(['e', 'E', 'f']).next(),
        _ => None,
    };
    digits.is_some_and(|digits| digits.chars().all(|digit| matches!(digit, '0' | '_' | '.')))
}
