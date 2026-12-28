use super::conditions::conditions;
use super::path_syntax::{UseLeaf, leaf_end, leaf_name, leaf_path, module_item, scope};
use super::prelude::{self, LocalPath};
use super::visibility;
use crate::structural_lint::architecture::extraction::references::{
    PathEnd, Reference, RustImport, Source, Target, WrittenIn,
};
use crate::structural_lint::source_reading;
use grammar_names::{Syntax, node};
use std::iter::successors;
use tree_sitter::Node;

pub(super) fn record(source: &mut Source<'_>, node: Node<'_>, target: Target) {
    let target = match target {
        Target::RustPath {
            path,
            end,
            scope,
            written_in,
            ..
        } => {
            let LocalPath { path, wildcards } = prelude::local_path(source, node, path);
            Target::RustPath {
                path: prelude::path(source, node, path),
                end,
                scope,
                wildcards,
                written_in,
            }
        }
        target @ (Target::RustMacro(_)
        | Target::RustDerive { .. }
        | Target::RustModule { .. }
        | Target::RustInclude { .. }
        | Target::PythonModule(_)
        | Target::PythonFrom { .. }) => target,
    };
    // DECISION: D146
    let test = source_reading::in_test_context(node, source.text);
    source.add(Reference {
        line: node.start_position().row + 1,
        target,
        test,
    });
}

pub(super) fn import_leaf(source: &mut Source<'_>, leaf: UseLeaf<'_>) {
    let node = leaf.node;
    let Some(path) = written(source, node, &leaf.prefix) else {
        return;
    };
    let name = leaf_name(&leaf, &path);
    let mut owners = successors(Some(node), Node::parent);
    let declaration = owners.find(|owner| owner.node_name() == node!(rust "use_declaration"));
    let declaration = declaration.unwrap_or(node);
    let access = visibility::access(declaration);
    let end = match (leaf_end(source, node, &name), access.private()) {
        (PathEnd::Unwritten, false) => PathEnd::TypeFirst,
        (end, _) => end,
    };
    path_use(
        source,
        node,
        WrittenPath {
            path: path.clone(),
            end,
        },
    );
    let module_binding = module_item(declaration);
    if module_binding {
        source.output.rust_imports.push(RustImport {
            name,
            path,
            end,
            scope: scope(source, node),
            access,
            conditions: conditions(source, declaration),
            test: visibility::test_code(source, declaration),
        });
    }
}

pub(super) fn qualified(source: &mut Source<'_>, node: Node<'_>) {
    if let Some(path) = written(source, node, "") {
        let owner = node.parent().map(|owner| owner.node_name());
        let generic = matches!(
            owner,
            Some(node!(rust "generic_type") | node!(rust "generic_type_with_turbofish"))
        );
        let end = match node.node_name() {
            node!(rust "scoped_type_identifier") => PathEnd::Module,
            _ if generic => PathEnd::Module,
            _ => PathEnd::Name,
        };
        path_use(source, node, WrittenPath { path, end });
    }
}

struct WrittenPath {
    path: String,
    end: PathEnd,
}

fn path_use(source: &mut Source<'_>, node: Node<'_>, written: WrittenPath) {
    let WrittenPath { path, end } = written;
    let scope = scope(source, node);
    let written_in = WrittenIn::Module;
    let target = Target::RustPath {
        path,
        end,
        scope,
        wildcards: Vec::new(),
        written_in,
    };
    record(source, node, target);
}

fn written(source: &mut Source<'_>, node: Node<'_>, prefix: &str) -> Option<String> {
    let path = leaf_path(source, node, prefix);
    let unread = path.is_none();
    if unread {
        source.unsupported(node, "Rust qualified path requires type resolution");
    }
    path
}
