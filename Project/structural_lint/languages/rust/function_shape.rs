use crate::structural_lint::languages::neutral_metrics::{
    Branch, Nest, boolean_parameters, branching, function_lines, nesting, parameter_count,
};
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::source_reading::{Code, Project, foreign_signature, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn declaration(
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
