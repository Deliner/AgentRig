mod blocking_async;
mod control_flow;
mod entry_table;
mod errors;
mod naming;
mod ownership;
mod panic_surface;
mod shell_command;
mod signature;
mod std_forms;
mod super_reach;
mod suppression;
mod test_code;
mod unsafe_site;
use crate::structural_lint::languages::neutral_metrics::{
    Analysis, Branch, Context, Nest, boolean_expression, boolean_parameters, branching, comment,
    condition, credential, function_lines, mixed_junction, nesting, parameter_count, reparse,
};
use crate::structural_lint::rule_identities::{Kind, Measurement, Reference, Structure};
use crate::structural_lint::source_reading::{
    Code, Project, foreign_signature, in_debug_only_context, in_test_context, text,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;
// DECISION: D017
// DECISION: D037
pub fn inspect(node: Node<'_>, source: Code<'_>, context: Context<'_>, analysis: &mut Analysis) {
    analysis.mixed_junctions.extend(mixed_junction(node));
    let output = &mut analysis.measurements;
    signature::inspect(node, source, context.project, output);
    ownership::inspect(node, source, context.pairs, output);
    control_flow::inspect(node, source, output);
    errors::inspect(node, source, output);
    naming::inspect(node, source, output);
    test_code::inspect(node, source, output);
    std_forms::inspect(node, source, output);
    by_name(node, source, context.project, output);
}
fn by_name(node: Node<'_>, source: Code<'_>, project: &dyn Project, output: &mut Vec<Measurement>) {
    match node.node_name() {
        node!(rust "source_file") => entry_table::inspect(node, source, output),
        node!(rust "line_comment") | node!(rust "block_comment") => comment(node, source, output),
        node!(rust "string_literal") | node!(rust "raw_string_literal") => {
            literal(node, source, output)
        }
        node!(rust "unsafe_block")
        | node!(rust "impl_item")
        | node!(rust "trait_item")
        | node!(rust "token_tree")
        | node!(rust "token_repetition") => {
            unsafe_site::inspect(node, source, output);
            panic_surface::definition_tokens(node, source, output);
            suppression::condition_tokens(node, source, output);
        }
        node!(rust "attribute_item") | node!(rust "inner_attribute_item") => {
            suppression::attribute(node, source, output)
        }
        node!(rust "static_item") => unsafe_site::inspect(node, source, output),
        node!(rust "macro_invocation") => invocation(node, source, output),
        node!(rust "call_expression") => call(node, source, output),
        node!(rust "scoped_identifier") => super_reach::inspect(node, source, output),
        node!(rust "use_wildcard") => wildcard_use(node, source, output),
        node!(rust "if_expression") => conditional(node, output),
        node!(rust "binary_expression") | node!(rust "let_chain") => {
            boolean_expression(node, output)
        }
        node!(rust "function_item")
        | node!(rust "function_signature_item")
        | node!(rust "closure_expression") => {
            declaration(node, source, project, output);
            unsafe_site::inspect(node, source, output);
        }
        _ => {}
    }
}
fn invocation(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    debug_macro(node, source, output);
    assertion_macro(node, source, output);
    panic_surface::panic_macro(node, source, output);
    suppression::condition_macro(node, source, output);
    macro_body(node, source, output);
}
fn literal(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    credential(node, source, output);
    let exempt = in_test_context(node, source);
    if exempt {
        return;
    }
    let first = node.start_position().row;
    output.push(Measurement {
        kind: Kind::Structure(Structure::EmbeddedText),
        line: first + 1,
        symbol: "literal".into(),
        actual: node.end_position().row - first + 1,
    });
}
fn call(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    panic_surface::panic_call(node, source, output);
    std_forms::call(node, source, output);
    panic_surface::catch(node, source, output);
    blocking_async::inspect(node, source, output);
    shell_command::inspect(node, source, output);
}
fn conditional(node: Node<'_>, output: &mut Vec<Measurement>) {
    let Some(test) = node.field(field!(rust "condition")) else {
        return;
    };
    let binding = test.node_name() == node!(rust "let_condition");
    if binding {
        return;
    }
    condition(test, output);
}
fn declaration(
    node: Node<'_>,
    source: Code<'_>,
    project: &dyn Project,
    output: &mut Vec<Measurement>,
) {
    let Some(parameters) = node.field(field!(rust "parameters")) else {
        return;
    };
    let mut cursor = parameters.walk();
    let count = parameters
        .named_children(&mut cursor)
        .filter(|parameter| {
            let excluded = matches!(
                parameter.node_name(),
                node!(rust "self_parameter")
                    | node!(rust "attribute_item")
                    | node!(rust "line_comment")
                    | node!(rust "block_comment")
            ) || parameter
                .field(field!(rust "pattern"))
                .is_some_and(|pattern| pattern.node_name() == node!(rust "self"));
            !excluded
        })
        .count();
    // DECISION: D229
    let judged = !foreign_signature(node, source, project);
    if judged {
        parameter_count(node, source, count, output);
        boolean_parameters(node, source, flag, output);
    }
    function_lines(node, source, output);
    nesting(node, source, classify, output);
    branching(node, source, branch, output);
}
fn debug_macro(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(path) = node.field(field!(rust "macro")) else {
        return;
    };
    let debug = text(path, source) == "dbg";
    if debug {
        output.push(Measurement {
            kind: Kind::Reference(Reference::DebugArtifact),
            line: node.start_position().row + 1,
            symbol: "dbg".into(),
            actual: 1,
        });
    }
}
fn assertion_macro(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(path) = node.field(field!(rust "macro")) else {
        return;
    };
    let name = text(path, source);
    let debug = matches!(name, "debug_assert" | "debug_assert_eq" | "debug_assert_ne");
    let gated =
        matches!(name, "assert" | "assert_eq" | "assert_ne") && in_debug_only_context(node, source);
    let assertion = debug || gated;
    if assertion {
        report_assertion(node, source, name, output);
    }
}
fn report_assertion(node: Node<'_>, source: Code<'_>, symbol: &str, output: &mut Vec<Measurement>) {
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(Reference::DebugAssertion),
        line: node.start_position().row + 1,
        symbol: symbol.into(),
        actual: 1,
    });
}
// DECISION: D094
fn macro_body(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let exempt = in_test_context(node, source);
    if exempt {
        return;
    }
    let scoped = fragment_measurements(node, source);
    output.extend(scoped.into_iter().filter(|measurement| {
        let panic = measurement.kind == Kind::Reference(Reference::PanicPath);
        !(panic && suppression::clippy_allowed(node, source, &measurement.symbol))
    }));
}
fn fragment_measurements(node: Node<'_>, source: Code<'_>) -> Vec<Measurement> {
    let mut cursor = node.walk();
    let Some(tree) = node
        .children(&mut cursor)
        .find(|child| child.node_name() == node!(rust "token_tree"))
    else {
        return Vec::new();
    };
    let span = tree.end_byte().saturating_sub(tree.start_byte());
    let empty = span < 2;
    if empty {
        return Vec::new();
    }
    let Some(inner) = source
        .as_str()
        .get(tree.start_byte() + 1..tree.end_byte() - 1)
    else {
        return Vec::new();
    };
    let fragment = ["fn probe(){call(", inner, ")}"].concat();
    let Some(parsed) = reparse(std::path::Path::new("macro.rs"), &fragment) else {
        return Vec::new();
    };
    let root = parsed.root_node();
    let mut scoped = Vec::new();
    scan_fragment(root, Code::new(source.path(), &fragment), &mut scoped);
    for measurement in &mut scoped {
        measurement.line += tree.start_position().row;
    }
    scoped
}
fn scan_fragment(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    match node.node_name() {
        node!(rust "call_expression") => {
            panic_surface::panic_call(node, source, output);
            std_forms::call(node, source, output);
            ownership::call(node, source, output);
        }
        node!(rust "macro_invocation") => panic_surface::panic_macro(node, source, output),
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        scan_fragment(child, source, output);
    }
}
fn wildcard_use(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let allowed = in_test_context(node, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Reference(Reference::WildcardImport),
        line: node.start_position().row + 1,
        symbol: "glob".into(),
        actual: 1,
    });
}
fn branch(node: Node<'_>) -> Branch {
    match node.node_name() {
        node!(rust "function_item")
        | node!(rust "function_signature_item")
        | node!(rust "closure_expression") => Branch::Boundary,
        node!(rust "if_expression") | node!(rust "match_expression") => Branch::Decision,
        _ => Branch::Plain,
    }
}
fn flag(parameter: Node<'_>, source: Code<'_>) -> bool {
    parameter
        .field(field!(rust "type"))
        .is_some_and(|annotation| {
            annotation.node_name() == node!(rust "primitive_type")
                && text(annotation, source) == "bool"
        })
}
fn classify(node: Node<'_>) -> Nest {
    match node.node_name() {
        node!(rust "function_item")
        | node!(rust "function_signature_item")
        | node!(rust "closure_expression") => Nest::Boundary,
        node!(rust "if_expression") => {
            let continuation = node
                .parent()
                .is_some_and(|parent| parent.node_name() == node!(rust "else_clause"));
            if continuation {
                Nest::Plain
            } else {
                Nest::Increment
            }
        }
        node!(rust "match_expression")
        | node!(rust "while_expression")
        | node!(rust "loop_expression")
        | node!(rust "for_expression") => Nest::Increment,
        _ => Nest::Plain,
    }
}
