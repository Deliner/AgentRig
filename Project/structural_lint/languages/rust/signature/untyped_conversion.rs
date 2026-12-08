use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Signature};
use crate::structural_lint::source_reading::{
    Code, in_test_context, last_segment, text, type_name,
};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

const CONVERSIONS: [&str; 6] = ["parse", "into", "try_into", "sum", "product", "collect"];
const TRAIT_CALLS: [(&str, &str); 5] = [
    ("From", "from"),
    ("Into", "into"),
    ("TryFrom", "try_from"),
    ("TryInto", "try_into"),
    ("FromStr", "from_str"),
];
const TRAIT_MODULES: [&str; 4] = ["std::convert", "core::convert", "std::str", "core::str"];

// DECISION: D171
pub(super) fn inspect(binding: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let typed = binding.field(field!(rust "type")).is_some();
    let plain = binding
        .field(field!(rust "pattern"))
        .is_some_and(|pattern| pattern.node_name() == node!(rust "identifier"));
    let value = (plain && !typed)
        .then(|| binding.field(field!(rust "value")))
        .flatten();
    let Some(call) = value.map(unwrapped) else {
        return;
    };
    let Some(symbol) = conversion(call, source) else {
        return;
    };
    let allowed = in_test_context(binding, source) || declared(call, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Signature(Signature::UntypedConversion),
        line: binding.start_position().row + 1,
        symbol: symbol.into(),
        actual: 1,
    });
}
// DECISION: D181
pub(super) fn trait_path(path: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let Some(symbol) = trait_call(path, source) else {
        return;
    };
    let allowed = bound(path, &symbol) || in_test_context(path, source);
    if allowed {
        return;
    }
    output.push(Measurement {
        kind: Kind::Signature(Signature::TraitPathCall),
        line: path.start_position().row + 1,
        symbol,
        actual: 1,
    });
}
fn trait_call(path: Node<'_>, source: Code<'_>) -> Option<String> {
    let owner = path.field(field!(rust "path"))?;
    let method = text(path.field(field!(rust "name"))?, source);
    let module = owner.field(field!(rust "path"));
    let anchored = match owner.node_name() {
        node!(rust "identifier") => true,
        node!(rust "scoped_identifier") => {
            module.is_some_and(|module| TRAIT_MODULES.contains(&text(module, source)))
        }
        _ => false,
    };
    let name = last_segment(owner, source);
    let paired = anchored && TRAIT_CALLS.contains(&(name, method));
    paired.then(|| [name, "::", method].concat())
}
fn bound(path: Node<'_>, symbol: &str) -> bool {
    let Some(binding) = std::iter::successors(Some(path), |node| node.parent())
        .zip(std::iter::successors(path.parent(), |node| node.parent()))
        .find(|(_, parent)| parent.node_name() == node!(rust "let_declaration"))
        .filter(|(child, parent)| parent.field(field!(rust "value")) == Some(*child))
        .map(|(_, parent)| parent)
    else {
        return false;
    };
    let typed = binding.field(field!(rust "type")).is_some();
    let plain = binding
        .field(field!(rust "pattern"))
        .is_some_and(|pattern| pattern.node_name() == node!(rust "identifier"));
    let converted = binding
        .field(field!(rust "value"))
        .map(unwrapped)
        .filter(|call| call.node_name() == node!(rust "call_expression"))
        .and_then(|call| call.field(field!(rust "function")))
        == Some(path);
    let owned = plain && converted && symbol == "From::from";
    typed || owned
}
fn unwrapped(node: Node<'_>) -> Node<'_> {
    let propagated = node.node_name() == node!(rust "try_expression");
    match node.named_child(0) {
        Some(inner) if propagated => unwrapped(inner),
        _ => node,
    }
}
fn conversion<'a>(call: Node<'_>, source: Code<'a>) -> Option<&'a str> {
    let invoked = call.node_name() == node!(rust "call_expression");
    let function = invoked
        .then(|| call.field(field!(rust "function")))
        .flatten()?;
    let empty = call.field(field!(rust "arguments"))?.named_child_count() == 0;
    match function.node_name() {
        node!(rust "field_expression") => {
            let name = text(function.field(field!(rust "field"))?, source);
            let converting = empty && CONVERSIONS.contains(&name);
            converting.then_some(name)
        }
        node!(rust "scoped_identifier") => {
            let owner = last_segment(function.field(field!(rust "path"))?, source);
            let name = text(function.field(field!(rust "name"))?, source);
            let defaulted = empty && owner == "Default" && name == "default";
            let converted = owner == "From" && name == "from";
            let generic = defaulted || converted;
            generic.then_some(name)
        }
        _ => None,
    }
}
fn declared(call: Node<'_>, source: Code<'_>) -> bool {
    let receiver = call
        .field(field!(rust "function"))
        .filter(|function| function.node_name() == node!(rust "field_expression"))
        .filter(|access| {
            access
                .field(field!(rust "field"))
                .is_some_and(|field| text(field, source) == "into")
        })
        .and_then(|access| access.field(field!(rust "value")))
        .filter(|value| value.node_name() == node!(rust "identifier"));
    let function = std::iter::successors(call.parent(), |node| node.parent())
        .find(|node| node.node_name() == node!(rust "function_item"));
    let (Some(receiver), Some(function)) = (receiver, function) else {
        return false;
    };
    let Some(declared) = parameter_type(function, text(receiver, source), source) else {
        return false;
    };
    let generic = declared.node_name() == node!(rust "type_identifier");
    if generic {
        return generic_bound(function, text(declared, source), source);
    }
    opaque(declared) && into_bound(declared, source)
}
fn opaque(declared: Node<'_>) -> bool {
    match declared.node_name() {
        node!(rust "abstract_type") => true,
        node!(rust "bounded_type") => declared.named_child(0).is_some_and(opaque),
        _ => false,
    }
}
fn parameter_type<'a>(function: Node<'a>, name: &str, source: Code<'_>) -> Option<Node<'a>> {
    let parameter = function
        .field(field!(rust "parameters"))
        .map(named_children)?
        .into_iter()
        .filter(|parameter| parameter.node_name() == node!(rust "parameter"))
        .find(|parameter| {
            parameter
                .field(field!(rust "pattern"))
                .is_some_and(|pattern| {
                    pattern.node_name() == node!(rust "identifier") && text(pattern, source) == name
                })
        })?;
    parameter.field(field!(rust "type"))
}
fn generic_bound(function: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let owner = std::iter::successors(function.parent(), |node| node.parent()).find(|node| {
        matches!(
            node.node_name(),
            node!(rust "impl_item") | node!(rust "trait_item")
        )
    });
    [Some(function), owner]
        .into_iter()
        .flatten()
        .flat_map(named_children)
        .filter(|part| {
            matches!(
                part.node_name(),
                node!(rust "type_parameters") | node!(rust "where_clause")
            )
        })
        .flat_map(named_children)
        .any(|item| constrains(item, name, source))
}
fn constrains(item: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let subject = item
        .field(field!(rust "name"))
        .or_else(|| item.field(field!(rust "left")));
    let named = subject.is_some_and(|subject| {
        subject.node_name() == node!(rust "type_identifier") && text(subject, source) == name
    });
    named
        && item
            .field(field!(rust "bounds"))
            .is_some_and(|bounds| into_bound(bounds, source))
}
fn into_bound(bound: Node<'_>, source: Code<'_>) -> bool {
    let named =
        bound.node_name() == node!(rust "generic_type") && type_name(bound, source) == Some("Into");
    let joined = matches!(
        bound.node_name(),
        node!(rust "abstract_type") | node!(rust "bounded_type") | node!(rust "trait_bounds")
    ) && named_children(bound)
        .into_iter()
        .any(|part| into_bound(part, source));
    named || joined
}
fn named_children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}
