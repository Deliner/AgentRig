use crate::structural_lint::source_reading::{Code, descendants, last_segment, text, type_name};
use grammar_names::{Syntax, field, node};
use std::collections::BTreeSet;
use tree_sitter::Node;

const CONVERSIONS: &[&str] = &["into", "to_owned", "to_string", "clone", "into_owned"];

pub(super) struct Owner<'a> {
    pub(super) name: &'a str,
    pub(super) plain: BTreeSet<String>,
    pub(super) source: Code<'a>,
}

pub(super) fn owned(implementation: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let target = implementation.field(field!(rust "type"));
    target.and_then(|path| type_name(path, source)) == Some(name)
}
impl Owner<'_> {
    pub(super) fn checked(&self, implementations: &[Node<'_>]) -> Option<String> {
        let checked = implementations
            .iter()
            .filter(|implementation| owned(**implementation, self.name, self.source))
            .filter(|implementation| {
                implementation
                    .field(field!(rust "trait"))
                    .is_none_or(|path| {
                        matches!(type_name(path, self.source), Some("TryFrom" | "FromStr"))
                    })
            })
            .flat_map(|implementation| functions(*implementation))
            .find(|function| self.checks(*function))?;
        let function = text(checked.field(field!(rust "name"))?, self.source);
        Some(format!("{}::{function}", self.name))
    }
    fn checks(&self, function: Node<'_>) -> bool {
        let (Some(parameters), Some(returned), Some(body)) = (
            function.field(field!(rust "parameters")),
            function.field(field!(rust "return_type")),
            function.field(field!(rust "body")),
        ) else {
            return false;
        };
        let constructor = self.refusable(returned) && !receives_self(parameters);
        constructor
            && parameter_names(parameters, self.source)
                .into_iter()
                .any(|parameter| {
                    checked(body, parameter, self.source) && self.stores(body, parameter)
                })
    }
    fn refusable(&self, returned: Node<'_>) -> bool {
        let wrapper = returned
            .field(field!(rust "type"))
            .filter(|_| returned.node_name() == node!(rust "generic_type"))
            .map_or("", |path| last_segment(path, self.source));
        let fallible = wrapper.ends_with("Result") || wrapper == "Option";
        let first = returned
            .field(field!(rust "type_arguments"))
            .and_then(|arguments| arguments.named_child(0));
        let built = first
            .and_then(|argument| type_name(argument, self.source))
            .is_some_and(|name| self.constructs(name));
        fallible && built
    }
    fn constructs(&self, name: &str) -> bool {
        name == "Self" || name == self.name
    }
    fn stores(&self, body: Node<'_>, parameter: &str) -> bool {
        descendants(body).into_iter().any(|node| {
            let fields = match node.node_name() {
                node!(rust "struct_expression") => self.initialized(node, parameter),
                node!(rust "call_expression") => self.positioned(node, parameter),
                _ => Vec::new(),
            };
            fields.iter().any(|field| self.plain.contains(field))
        })
    }
    fn initialized(&self, expression: Node<'_>, parameter: &str) -> Vec<String> {
        let built = expression
            .field(field!(rust "name"))
            .filter(|name| name.node_name() == node!(rust "type_identifier"))
            .is_some_and(|name| self.constructs(text(name, self.source)));
        let Some(list) = built
            .then(|| expression.field(field!(rust "body")))
            .flatten()
        else {
            return Vec::new();
        };
        let mut cursor = list.walk();
        let initializers: Vec<_> = list.named_children(&mut cursor).collect();
        initializers
            .into_iter()
            .filter_map(|initializer| {
                let shorthand =
                    initializer.node_name() == node!(rust "shorthand_field_initializer");
                let (field, value) = if shorthand {
                    (initializer.named_child(0)?, initializer.named_child(0)?)
                } else {
                    let field = initializer.field(field!(rust "field"))?;
                    (field, initializer.field(field!(rust "value"))?)
                };
                passes(value, parameter, self.source).then(|| text(field, self.source).to_owned())
            })
            .collect()
    }
    fn positioned(&self, call: Node<'_>, parameter: &str) -> Vec<String> {
        let built = call
            .field(field!(rust "function"))
            .filter(|function| function.node_name() == node!(rust "identifier"))
            .is_some_and(|function| self.constructs(text(function, self.source)));
        let Some(arguments) = built
            .then(|| call.field(field!(rust "arguments")))
            .flatten()
        else {
            return Vec::new();
        };
        let mut cursor = arguments.walk();
        let values: Vec<_> = arguments
            .named_children(&mut cursor)
            .filter(|value| !value.is_extra())
            .collect();
        values
            .into_iter()
            .enumerate()
            .filter(|(_, value)| passes(*value, parameter, self.source))
            .map(|(position, _)| position.to_string())
            .collect()
    }
}
fn functions(implementation: Node<'_>) -> Vec<Node<'_>> {
    let Some(body) = implementation.field(field!(rust "body")) else {
        return Vec::new();
    };
    let mut cursor = body.walk();
    body.named_children(&mut cursor)
        .filter(|item| item.node_name() == node!(rust "function_item"))
        .collect()
}
fn receives_self(parameters: Node<'_>) -> bool {
    let mut cursor = parameters.walk();
    parameters.named_children(&mut cursor).any(|parameter| {
        let pattern = parameter.field(field!(rust "pattern"));
        let receiver = pattern.is_some_and(|pattern| pattern.node_name() == node!(rust "self"));
        parameter.node_name() == node!(rust "self_parameter") || receiver
    })
}
fn parameter_names<'a>(parameters: Node<'_>, source: Code<'a>) -> Vec<&'a str> {
    let mut cursor = parameters.walk();
    parameters
        .named_children(&mut cursor)
        .filter(|parameter| parameter.node_name() == node!(rust "parameter"))
        .filter_map(|parameter| parameter.field(field!(rust "pattern")))
        .filter(|pattern| pattern.node_name() == node!(rust "identifier"))
        .map(|pattern| text(pattern, source))
        .collect()
}
fn checked(body: Node<'_>, parameter: &str, source: Code<'_>) -> bool {
    let names = derived(body, parameter, source);
    descendants(body)
        .into_iter()
        .any(|node| match node.node_name() {
            node!(rust "if_expression") => guarded(node, &names, source),
            node!(rust "macro_invocation") => ensured(node, &names, source),
            node!(rust "call_expression") => gated(node, &names, source),
            _ => false,
        })
}
// DECISION: D135
fn derived<'a>(body: Node<'_>, parameter: &'a str, source: Code<'a>) -> Vec<&'a str> {
    let mut declarations: Vec<_> = descendants(body)
        .into_iter()
        .filter(|node| node.node_name() == node!(rust "let_declaration"))
        .collect();
    declarations.sort_by_key(|declaration| declaration.start_byte());
    let mut names = vec![parameter];
    for declaration in declarations {
        let bound = declaration
            .field(field!(rust "pattern"))
            .filter(|pattern| pattern.node_name() == node!(rust "identifier"));
        let tainted = declaration
            .field(field!(rust "value"))
            .is_some_and(|value| mentions(value, &names, source));
        names.extend(bound.filter(|_| tainted).map(|bound| text(bound, source)));
    }
    names
}
fn guarded(branch: Node<'_>, names: &[&str], source: Code<'_>) -> bool {
    let tested = branch
        .field(field!(rust "condition"))
        .is_some_and(|condition| mentions(condition, names, source));
    let refused = [field!(rust "consequence"), field!(rust "alternative")]
        .into_iter()
        .filter_map(|arm| branch.field(arm))
        .any(|arm| refuses(arm, source));
    tested && refused
}
fn ensured(invocation: Node<'_>, names: &[&str], source: Code<'_>) -> bool {
    let named = invocation
        .field(field!(rust "macro"))
        .is_some_and(|path| last_segment(path, source) == "ensure");
    let mut cursor = invocation.walk();
    let tree = invocation
        .children(&mut cursor)
        .find(|child| child.node_name() == node!(rust "token_tree"));
    let condition = tree.is_some_and(|tree| {
        let mut cursor = tree.walk();
        let tokens: Vec<_> = tree.children(&mut cursor).collect();
        tokens
            .into_iter()
            .take_while(|token| token.node_name() != node!(rust ","))
            .any(|token| mentions(token, names, source))
    });
    named && condition
}
fn gated(call: Node<'_>, names: &[&str], source: Code<'_>) -> bool {
    let Some(method) = call
        .field(field!(rust "function"))
        .filter(|function| function.node_name() == node!(rust "field_expression"))
    else {
        return false;
    };
    let named = method
        .field(field!(rust "field"))
        .is_some_and(|field| matches!(text(field, source), "then" | "then_some"));
    named
        && method
            .field(field!(rust "value"))
            .is_some_and(|receiver| mentions(receiver, names, source))
}
fn refuses(arm: Node<'_>, source: Code<'_>) -> bool {
    let explicit = descendants(arm)
        .into_iter()
        .any(|node| match node.node_name() {
            node!(rust "return_expression") => node
                .named_child(0)
                .is_some_and(|value| refusal(value, source)),
            node!(rust "macro_invocation") => node
                .field(field!(rust "macro"))
                .is_some_and(|path| matches!(last_segment(path, source), "bail" | "panic")),
            _ => false,
        });
    let block = match arm.node_name() {
        node!(rust "else_clause") => arm.named_child(0),
        _ => Some(arm),
    };
    let tail = block.and_then(|block| {
        let mut cursor = block.walk();
        let statements: Vec<_> = block.named_children(&mut cursor).collect();
        statements
            .into_iter()
            .rfind(|statement| !statement.is_extra())
    });
    explicit || tail.is_some_and(|value| refusal(value, source))
}
fn refusal(value: Node<'_>, source: Code<'_>) -> bool {
    match value.node_name() {
        node!(rust "call_expression") => value
            .field(field!(rust "function"))
            .is_some_and(|function| last_segment(function, source) == "Err"),
        node!(rust "identifier") => text(value, source) == "None",
        _ => false,
    }
}
fn mentions(node: Node<'_>, names: &[&str], source: Code<'_>) -> bool {
    descendants(node).into_iter().any(|token| {
        let named =
            token.node_name() == node!(rust "identifier") && names.contains(&text(token, source));
        let qualified = token.prev_sibling().is_some_and(|previous| {
            matches!(previous.node_name(), node!(rust ".") | node!(rust "::"))
        });
        named && !qualified
    })
}
fn passes(value: Node<'_>, parameter: &str, source: Code<'_>) -> bool {
    match value.node_name() {
        node!(rust "identifier") => text(value, source) == parameter,
        node!(rust "call_expression") => {
            conversion(value, source).is_some_and(|receiver| passes(receiver, parameter, source))
        }
        _ => false,
    }
}
fn conversion<'a>(call: Node<'a>, source: Code<'_>) -> Option<Node<'a>> {
    let method = call
        .field(field!(rust "function"))
        .filter(|function| function.node_name() == node!(rust "field_expression"))?;
    let name = text(method.field(field!(rust "field"))?, source);
    let nullary = call.field(field!(rust "arguments"))?.named_child_count() == 0;
    (CONVERSIONS.contains(&name) && nullary).then_some(())?;
    method.field(field!(rust "value"))
}
