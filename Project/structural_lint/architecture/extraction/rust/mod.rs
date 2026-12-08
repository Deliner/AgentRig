mod attributes;
mod calls;
mod conditions;
mod macros;
mod path_syntax;
mod prelude;
mod recording;
#[cfg(test)]
mod tests;

use super::references::{RustItem, Source, Target};
use grammar_names::{Syntax, field, node};
use path_syntax::{compact, module_item, scope, use_leaves};
pub(crate) use prelude::origin as prelude_origin;
use recording::{import_leaf, record, use_leaf};
use tree_sitter::Node;

// DECISION: D258
pub(super) fn declares_only(root: Node<'_>) -> bool {
    let mut cursor = root.walk();
    root.named_children(&mut cursor).all(declaration)
}

// DECISION: D258
fn declaration(node: Node<'_>) -> bool {
    match node.node_name() {
        node!(rust "mod_item") => node.field(field!(rust "body")).is_none(),
        node!(rust "attribute_item")
        | node!(rust "inner_attribute_item")
        | node!(rust "line_comment")
        | node!(rust "block_comment") => true,
        _ => false,
    }
}

pub(super) fn inspect(source: &mut Source<'_>, node: Node<'_>) -> bool {
    match node.node_name() {
        node!(rust "use_declaration") => {
            imports(source, node);
            return false;
        }
        node!(rust "scoped_identifier") | node!(rust "scoped_type_identifier") => {
            return qualified(source, node);
        }
        node!(rust "mod_item") => module(source, node),
        node!(rust "function_item")
        | node!(rust "struct_item")
        | node!(rust "enum_item")
        | node!(rust "union_item")
        | node!(rust "type_item")
        | node!(rust "trait_item")
        | node!(rust "const_item")
        | node!(rust "static_item") => item(source, node),
        node!(rust "attribute_item") | node!(rust "inner_attribute_item") => {
            attributes::inspect(source, node);
            return false;
        }
        node!(rust "macro_definition") => {
            macros::definition(source, node);
            return false;
        }
        node!(rust "macro_invocation") => {
            macros::inspect(source, node);
            return false;
        }
        node!(rust "call_expression") => calls::inspect(source, node),
        node!(rust "visibility_modifier") => return false,
        _ => {}
    }
    true
}

fn imports(source: &mut Source<'_>, node: Node<'_>) {
    if let Some(argument) = node.field(field!(rust "argument")) {
        for leaf in use_leaves(source, argument, "") {
            import_leaf(source, leaf);
        }
    }
}

fn qualified(source: &mut Source<'_>, node: Node<'_>) -> bool {
    use_leaf(source, node, "");
    node.field(field!(rust "path")).is_some_and(|path| {
        matches!(
            path.node_name(),
            node!(rust "generic_type") | node!(rust "bracketed_type")
        )
    })
}

fn module(source: &mut Source<'_>, node: Node<'_>) {
    let local = !module_item(node);
    if local {
        source.unsupported(node, "block-local modules require lexical scope resolution");
        return;
    }
    if let Some(name) = node.field(field!(rust "name")) {
        let mut path = scope(source, node);
        path.push(compact(source.text(name)));
        let file = attributes::module_path(source, node);
        let visible = node
            .named_child(0)
            .is_some_and(|first| first.node_name() == node!(rust "visibility_modifier"));
        record(
            source,
            node,
            Target::RustModule {
                path,
                inline: node.field(field!(rust "body")).is_some(),
                private: !visible,
                file,
            },
        );
    }
}

fn item(source: &mut Source<'_>, node: Node<'_>) {
    let module_binding = module_item(node);
    let name = module_binding
        .then(|| node.field(field!(rust "name")))
        .flatten();
    if let Some(name) = name {
        source.output.rust_items.push(RustItem {
            name: compact(source.text(name)),
            scope: scope(source, node),
        });
    }
}
