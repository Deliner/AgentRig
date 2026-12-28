use super::attributes;
use super::calls;
use super::conditions::conditions;
use super::macros;
use super::path_syntax::{
    compact, foreign_items, module_item, namespace, scope, use_leaves, variant_names,
};
use super::recording::{self, import_leaf, record};
use super::visibility;
use crate::structural_lint::architecture::extraction::references::{
    Namespace, PathEnd, RustImport, RustItem, RustVariant, Source, Target,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub fn inspect(source: &mut Source<'_>, node: Node<'_>) -> bool {
    let whole = read_as_a_whole(source, node);
    if whole {
        return false;
    }
    match node.node_name() {
        node!(rust "scoped_identifier") | node!(rust "scoped_type_identifier") => {
            return qualified(source, node);
        }
        node!(rust "extern_crate_declaration") => named_crate(source, node),
        node!(rust "mod_item") => module(source, node),
        node!(rust "function_item")
        | node!(rust "struct_item")
        | node!(rust "enum_item")
        | node!(rust "union_item")
        | node!(rust "type_item")
        | node!(rust "trait_item")
        | node!(rust "const_item")
        | node!(rust "static_item") => item(source, node),
        node!(rust "foreign_mod_item") => foreign(source, node),
        node!(rust "call_expression") => calls::inspect(source, node),
        _ => {}
    }
    true
}

fn read_as_a_whole(source: &mut Source<'_>, node: Node<'_>) -> bool {
    match node.node_name() {
        node!(rust "use_declaration") => imports(source, node),
        node!(rust "attribute_item") | node!(rust "inner_attribute_item") => {
            attributes::inspect(source, node);
        }
        node!(rust "macro_definition") => macros::definition(source, node),
        node!(rust "macro_invocation") => macros::inspect(source, node),
        node!(rust "visibility_modifier") => visibility::inspect(source, node),
        _ => return false,
    }
    true
}

fn imports(source: &mut Source<'_>, node: Node<'_>) {
    visibility::of_use(source, node);
    if let Some(argument) = node.field(field!(rust "argument")) {
        for leaf in use_leaves(source, argument, "") {
            import_leaf(source, leaf);
        }
    }
}

fn named_crate(source: &mut Source<'_>, node: Node<'_>) {
    let named = |name: Option<Node<'_>>| name.map(|name| compact(source.text(name)));
    let origin = named(node.field(field!(rust "name")));
    let Some(origin) = origin.filter(|_| module_item(node)) else {
        return;
    };
    let import = RustImport {
        name: named(node.field(field!(rust "alias"))).unwrap_or_else(|| origin.clone()),
        path: origin,
        end: PathEnd::Module,
        scope: scope(source, node),
        access: visibility::access(node),
        conditions: conditions(source, node),
        test: visibility::test_code(source, node),
    };
    source.output.rust_crates.push(import);
}

fn qualified(source: &mut Source<'_>, node: Node<'_>) -> bool {
    recording::qualified(source, node);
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
        record(
            source,
            node,
            Target::RustModule {
                path,
                inline: node.field(field!(rust "body")).is_some(),
                access: visibility::access(node),
                conditions: conditions(source, node),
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
    if let Some((name, namespace)) = name.zip(namespace(node)) {
        let item = |namespace, access| RustItem {
            name: compact(source.text(name)),
            scope: scope(source, node),
            access,
            conditions: conditions(source, node),
            offered: None,
            namespace,
        };
        let named = compact(source.text(name)) != "_";
        let declared = RustItem {
            offered: named.then(|| visibility::offered(source, node)).flatten(),
            ..item(namespace, visibility::access(node))
        };
        let constructor = calls::constructed(node)
            .then(|| item(Namespace::Values, visibility::constructor(node)));
        let items = [declared].into_iter().chain(constructor);
        let items = Vec::from_iter(items);
        source.output.rust_items.extend(items);
        variants(source, node);
    }
}

fn variants(source: &mut Source<'_>, item: Node<'_>) {
    let Some(owner) = item.field(field!(rust "name")) else {
        return;
    };
    for name in variant_names(item) {
        source.output.rust_variants.push(RustVariant {
            scope: scope(source, item),
            owner: compact(source.text(owner)),
            name: compact(source.text(name)),
        });
    }
}

fn foreign(source: &mut Source<'_>, block: Node<'_>) {
    let items = foreign_items(block).into_iter();
    let items = items.filter(|_| module_item(block)).filter_map(|node| {
        let name = node.field(field!(rust "name"))?;
        Some(RustItem {
            name: compact(source.text(name)),
            scope: scope(source, node),
            access: visibility::access(node),
            conditions: [conditions(source, node), conditions(source, block)].concat(),
            offered: None,
            namespace: namespace(node)?,
        })
    });
    let items = Vec::from_iter(items);
    source.output.rust_items.extend(items);
}
