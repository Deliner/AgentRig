use super::neutral_metrics::{
    Analysis, Branch, Context, Nest, boolean_expression, boolean_parameters, branching, comment,
    condition, credential, function_lines, mixed_junction, nesting, parameter_count,
};
use super::python_override::foreign_override;
use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Reference};
use crate::structural_lint::source_reading::{Code, Project, text};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

// DECISION: D017
fn method_receiver(node: Node<'_>, source: Code<'_>) -> bool {
    let parent = node.parent();
    let decorated =
        parent.filter(|parent| parent.node_name() == node!(python "decorated_definition"));
    if let Some(wrapper) = decorated {
        let mut cursor = wrapper.walk();
        let static_method = wrapper.named_children(&mut cursor).any(|child| {
            child.node_name() == node!(python "decorator")
                && text(child, source).trim() == "@staticmethod"
        });
        if static_method {
            return false;
        }
    }
    let container = decorated.unwrap_or(node).parent();
    container
        .and_then(|block| block.parent())
        .is_some_and(|parent| parent.node_name() == node!(python "class_definition"))
}
// DECISION: D037
fn statement(node: Node<'_>, output: &mut Vec<Measurement>) {
    let mut cursor = node.walk();
    let mut values = node
        .named_children(&mut cursor)
        .filter(|child| !child.is_extra());
    let lone_string = values
        .next()
        .is_some_and(|value| value.node_name() == node!(python "string"))
        && values.next().is_none();
    if lone_string {
        output.push(Measurement {
            kind: Kind::Reference(Reference::Comment),
            line: node.start_position().row + 1,
            symbol: "docstring".into(),
            actual: 1,
        });
    }
}
pub fn inspect(node: Node<'_>, source: Code<'_>, context: Context<'_>, analysis: &mut Analysis) {
    analysis.mixed_junctions.extend(mixed_junction(node));
    let output = &mut analysis.measurements;
    match node.node_name() {
        node!(python "comment") => comment(node, source, output),
        node!(python "string") => credential(node, source, output),
        node!(python "expression_statement") => statement(node, output),
        node!(python "except_clause") => silent_except(node, output),
        node!(python "decorator") => disabled_test(node, source, output),
        node!(python "import_from_statement") => wildcard_import(node, output),
        node!(python "boolean_operator") => boolean_expression(node, output),
        node!(python "if_statement") | node!(python "elif_clause") => {
            let Some(test) = node.field(field!(python "condition")) else {
                return;
            };
            condition(test, output);
        }
        node!(python "conditional_expression") => ternary(node, output),
        node!(python "if_clause") => {
            let mut cursor = node.walk();
            let Some(test) = node
                .named_children(&mut cursor)
                .find(|child| !child.is_extra())
            else {
                return;
            };
            condition(test, output);
        }
        node!(python "function_definition") | node!(python "lambda") => {
            measure(node, source, context.project, output)
        }
        _ => {}
    }
}
fn ternary(node: Node<'_>, output: &mut Vec<Measurement>) {
    let mut cursor = node.walk();
    let mut operands = node
        .named_children(&mut cursor)
        .filter(|child| !child.is_extra());
    let _consequence = operands.next();
    let Some(test) = operands.next() else {
        return;
    };
    condition(test, output);
}
// DECISION: D069
// DECISION: D074
fn disabled_test(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(expression) = node.named_child(0) else {
        return;
    };
    let call = expression.node_name() == node!(python "call");
    let callee = if call {
        expression.field(field!(python "function"))
    } else {
        Some(expression)
    };
    let disabled = callee
        .map(|callee| text(callee, source))
        .is_some_and(|path| matches!(path, "pytest.mark.skip" | "pytest.mark.skipif"));
    if disabled {
        output.push(Measurement {
            kind: Kind::Reference(Reference::DisabledTest),
            line: node.start_position().row + 1,
            symbol: "skip".into(),
            actual: 1,
        });
    }
}
// DECISION: D085
fn wildcard_import(node: Node<'_>, output: &mut Vec<Measurement>) {
    let mut cursor = node.walk();
    let glob = node
        .named_children(&mut cursor)
        .any(|child| child.node_name() == node!(python "wildcard_import"));
    if glob {
        output.push(Measurement {
            kind: Kind::Reference(Reference::WildcardImport),
            line: node.start_position().row + 1,
            symbol: "glob".into(),
            actual: 1,
        });
    }
}
fn silent_except(node: Node<'_>, output: &mut Vec<Measurement>) {
    let mut cursor = node.walk();
    let Some(body) = node
        .named_children(&mut cursor)
        .find(|child| child.node_name() == node!(python "block"))
    else {
        return;
    };
    let mut inner = body.walk();
    let mut statements = body
        .named_children(&mut inner)
        .filter(|child| !child.is_extra());
    let Some(first) = statements.next() else {
        return;
    };
    let silent = first.node_name() == node!(python "pass_statement") && statements.next().is_none();
    if silent {
        output.push(Measurement {
            kind: Kind::Reference(Reference::SilentError),
            line: node.start_position().row + 1,
            symbol: "except".into(),
            actual: 1,
        });
    }
}
// DECISION: D229
fn measure(node: Node<'_>, source: Code<'_>, project: &dyn Project, output: &mut Vec<Measurement>) {
    let own_signature = !foreign_override(node, source, project);
    if own_signature {
        let count = declared_parameters(node);
        let receiver = method_receiver(node, source) && count > 0;
        parameter_count(node, source, count - usize::from(receiver), output);
        boolean_parameters(node, source, flag, output);
    }
    function_lines(node, source, output);
    nesting(node, source, classify, output);
    branching(node, source, branch, output);
}
// DECISION: D063
fn branch(node: Node<'_>) -> Branch {
    match node.node_name() {
        node!(python "function_definition") | node!(python "lambda") => Branch::Boundary,
        node!(python "if_statement")
        | node!(python "elif_clause")
        | node!(python "conditional_expression")
        | node!(python "match_statement") => Branch::Decision,
        _ => Branch::Plain,
    }
}
// DECISION: D062
fn flag(parameter: Node<'_>, source: Code<'_>) -> bool {
    let annotated = parameter
        .field(field!(python "type"))
        .is_some_and(|annotation| text(annotation, source).trim() == "bool");
    let defaulted = parameter
        .field(field!(python "value"))
        .is_some_and(|value| {
            matches!(
                value.node_name(),
                node!(python "true") | node!(python "false")
            )
        });
    annotated || defaulted
}
// DECISION: D061
fn classify(node: Node<'_>) -> Nest {
    match node.node_name() {
        node!(python "function_definition") | node!(python "lambda") => Nest::Boundary,
        node!(python "if_statement")
        | node!(python "for_statement")
        | node!(python "while_statement")
        | node!(python "with_statement")
        | node!(python "try_statement")
        | node!(python "match_statement") => Nest::Increment,
        _ => Nest::Plain,
    }
}

fn declared_parameters(node: Node<'_>) -> usize {
    node.field(field!(python "parameters"))
        .map(|parameters| {
            let mut cursor = parameters.walk();
            parameters
                .named_children(&mut cursor)
                .filter(|parameter| {
                    !matches!(
                        parameter.node_name(),
                        node!(python "keyword_separator")
                            | node!(python "positional_separator")
                            | node!(python "comment")
                    )
                })
                .count()
        })
        .unwrap_or(0)
}
