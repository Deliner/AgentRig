use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Structure};
use crate::structural_lint::source_reading::{
    Code, attribute_path, attributed, last_segment, text,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const LIBRARY: &str = "lib.rs";
const TABLES: [&str; 2] = ["mod.rs", LIBRARY];
const COMPILER_MACROS: [&str; 3] = ["proc_macro", "proc_macro_derive", "proc_macro_attribute"];

pub(super) fn inspect(root: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let name = source.path().file_name().and_then(|name| name.to_str());
    let Some(entry) = name.filter(|name| TABLES.contains(name)) else {
        return;
    };
    let mut cursor = root.walk();
    for item in root.named_children(&mut cursor) {
        let required = entry == LIBRARY && attributed(item, source, compiler_macro);
        let listed = required || table_line(item);
        if listed {
            continue;
        }
        let symbol = item.field(field!(rust "name")).map_or_else(
            || item.node_name().to_string(),
            |name| text(name, source).to_string(),
        );
        output.push(Measurement {
            kind: Kind::Structure(Structure::EntryCode),
            line: item.start_position().row + 1,
            symbol,
            actual: 1,
        });
    }
}
fn table_line(item: Node<'_>) -> bool {
    match item.node_name() {
        node!(rust "mod_item") => item.field(field!(rust "body")).is_none(),
        node!(rust "use_declaration")
        | node!(rust "attribute_item")
        | node!(rust "inner_attribute_item")
        | node!(rust "line_comment")
        | node!(rust "block_comment") => true,
        _ => false,
    }
}
fn compiler_macro(attribute: Node<'_>, source: Code<'_>) -> bool {
    attribute_path(attribute)
        .is_some_and(|path| COMPILER_MACROS.contains(&last_segment(path, source)))
}
