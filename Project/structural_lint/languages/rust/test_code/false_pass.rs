use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{
    Code, attribute_path, cfg_excludes, descendants, in_test_context, last_segment, text,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D169
pub(super) fn inspect(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    match node.node_name() {
        node!(rust "attribute_item") => {
            untargeted_panic(node, source, output);
            test_substitution(node, source, output);
        }
        node!(rust "inner_attribute_item") => test_substitution(node, source, output),
        _ => {}
    }
}
fn untargeted_panic(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(path) = attribute_path(node) else {
        return;
    };
    let other = last_segment(path, source) != "should_panic";
    if other {
        return;
    }
    let Some(attribute) = path.parent() else {
        return;
    };
    let valued = attribute.field(field!(rust "value")).is_some();
    let expected = attribute
        .field(field!(rust "arguments"))
        .is_some_and(|arguments| names_expected(arguments, source));
    let targeted = valued || expected;
    if targeted {
        return;
    }
    report(node, Reference::UntargetedPanic, "should_panic", output);
}
fn names_expected(arguments: Node<'_>, source: Code<'_>) -> bool {
    descendants(arguments).into_iter().any(|token| {
        token.node_name() == node!(rust "identifier") && text(token, source) == "expected"
    })
}
fn test_substitution(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let item = node.parent().is_some_and(|parent| {
        matches!(
            parent.node_name(),
            node!(rust "source_file") | node!(rust "declaration_list")
        )
    });
    let substituted = item && cfg_excludes(node, source, "test");
    let other = !substituted;
    if other {
        return;
    }
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    report(node, Reference::TestSubstitution, "cfg", output);
}
fn report(node: Node<'_>, reference: Reference, symbol: &str, output: &mut Vec<Measurement>) {
    output.push(Measurement {
        kind: Kind::Reference(reference),
        line: node.start_position().row + 1,
        symbol: symbol.into(),
        actual: 1,
    });
}
