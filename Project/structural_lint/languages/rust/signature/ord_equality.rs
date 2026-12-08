use crate::structural_lint::rule_identities::Measurement;
use crate::structural_lint::rule_identities::{Kind, Signature};
use crate::structural_lint::source_reading::{
    Code, descendants, in_test_context, plain_name, text, type_name,
};
use grammar_names::{Syntax, field, node};
use std::collections::BTreeSet;
use tree_sitter::Node;

type Fields = BTreeSet<String>;

struct Implementation<'a> {
    node: Node<'a>,
    owner: &'a str,
    contract: Option<&'a str>,
}
struct Owner<'s, 'a> {
    name: &'a str,
    root: Node<'a>,
    implementations: &'s [Implementation<'a>],
    source: Code<'a>,
}

// DECISION: D119
pub(super) fn inspect<'a>(root: Node<'a>, source: Code<'a>, output: &mut Vec<Measurement>) {
    let implementations: Vec<_> = descendants(root)
        .into_iter()
        .filter_map(|node| implementation(node, source))
        .collect();
    for ordering in &implementations {
        let owner = Owner {
            name: ordering.owner,
            root,
            implementations: &implementations,
            source,
        };
        let allowed = in_test_context(ordering.node, source);
        let symbol = if allowed {
            None
        } else {
            mismatch(ordering, &owner)
        };
        if let Some(symbol) = symbol {
            output.push(Measurement {
                kind: Kind::Signature(Signature::OrdEqMismatch),
                line: ordering.node.start_position().row + 1,
                symbol,
                actual: 1,
            });
        }
    }
}
fn implementation<'a>(node: Node<'a>, source: Code<'a>) -> Option<Implementation<'a>> {
    (node.node_name() == node!(rust "impl_item")).then_some(())?;
    Some(Implementation {
        node,
        owner: type_name(node.field(field!(rust "type"))?, source)?,
        contract: node
            .field(field!(rust "trait"))
            .and_then(|contract| plain_name(contract, source)),
    })
}
fn mismatch<'a>(ordering: &Implementation<'a>, owner: &Owner<'_, 'a>) -> Option<String> {
    let method = match ordering.contract? {
        "Ord" => "cmp",
        "PartialOrd" if !owner.implements("Ord") => "partial_cmp",
        _ => return None,
    };
    let order = owner.reads(method_body(ordering.node, method, owner.source)?, method)?;
    let equality = owner.equality()?;
    let sides = [
        ("equality-only", equality.difference(&order)),
        ("order-only", order.difference(&equality)),
    ];
    let parts: Vec<String> = sides
        .into_iter()
        .filter_map(|(label, fields)| {
            let fields: Vec<&str> = fields.map(String::as_str).collect();
            (!fields.is_empty()).then(|| format!("{label} {}", fields.join(", ")))
        })
        .collect();
    (!parts.is_empty()).then(|| {
        format!(
            "{name}: {parts}",
            name = owner.name,
            parts = parts.join("; ")
        )
    })
}
impl<'a> Owner<'_, 'a> {
    fn own(&self) -> impl Iterator<Item = &Implementation<'a>> {
        self.implementations
            .iter()
            .filter(|implementation| implementation.owner == self.name)
    }
    fn implements(&self, contract: &str) -> bool {
        self.own()
            .any(|implementation| implementation.contract == Some(contract))
    }
    fn equality(&self) -> Option<Fields> {
        let manual = self
            .own()
            .find(|implementation| implementation.contract == Some("PartialEq"));
        match manual {
            Some(manual) => self.reads(method_body(manual.node, "eq", self.source)?, "eq"),
            None => derived_fields(self.root, self.name, self.source),
        }
    }
    fn reads(&self, body: Node<'a>, method: &'a str) -> Option<Fields> {
        self.collect(body, &mut BTreeSet::from([method]))
    }
    fn collect(&self, body: Node<'a>, visited: &mut BTreeSet<&'a str>) -> Option<Fields> {
        let mut fields = Fields::new();
        let receivers = descendants(body)
            .into_iter()
            .filter(|node| receiver(*node, self.source));
        for receiver in receivers {
            let access = field_access(receiver)?;
            let name = text(access.field(field!(rust "field"))?, self.source);
            let method = called(access);
            let reached = if method {
                self.call(name, visited)?
            } else {
                Fields::from([name.to_owned()])
            };
            fields.extend(reached);
        }
        Some(fields)
    }
    fn call(&self, name: &'a str, visited: &mut BTreeSet<&'a str>) -> Option<Fields> {
        let repeated = !visited.insert(name);
        if repeated {
            return Some(Fields::new());
        }
        let bodies: Vec<_> = self
            .own()
            .filter_map(|implementation| method_body(implementation.node, name, self.source))
            .collect();
        (!bodies.is_empty()).then_some(())?;
        let mut fields = Fields::new();
        for body in bodies {
            fields.extend(self.collect(body, visited)?);
        }
        Some(fields)
    }
}
fn method_body<'a>(implementation: Node<'a>, name: &str, source: Code<'_>) -> Option<Node<'a>> {
    let body = implementation.field(field!(rust "body"))?;
    let mut cursor = body.walk();
    let method = body.named_children(&mut cursor).find(|item| {
        let named = item
            .field(field!(rust "name"))
            .is_some_and(|identifier| text(identifier, source) == name);
        item.node_name() == node!(rust "function_item") && named
    })?;
    method.field(field!(rust "body"))
}
fn receiver(node: Node<'_>, source: Code<'_>) -> bool {
    let named_self = node.node_name() == node!(rust "identifier") && text(node, source) == "self";
    node.node_name() == node!(rust "self") || named_self
}
fn field_access(receiver: Node<'_>) -> Option<Node<'_>> {
    receiver.parent().filter(|parent| {
        parent.node_name() == node!(rust "field_expression")
            && parent.field(field!(rust "value")) == Some(receiver)
    })
}
fn called(access: Node<'_>) -> bool {
    access.parent().is_some_and(|parent| {
        parent.node_name() == node!(rust "call_expression")
            && parent.field(field!(rust "function")) == Some(access)
    })
}
fn derived_fields(root: Node<'_>, name: &str, source: Code<'_>) -> Option<Fields> {
    let definition = descendants(root).into_iter().find(|node| {
        let named = node
            .field(field!(rust "name"))
            .is_some_and(|identifier| text(identifier, source) == name);
        node.node_name() == node!(rust "struct_item") && named
    })?;
    derives_equality(definition, source).then_some(())?;
    let body = definition
        .field(field!(rust "body"))
        .filter(|body| body.node_name() == node!(rust "field_declaration_list"))?;
    let mut cursor = body.walk();
    let fields: Fields = body
        .named_children(&mut cursor)
        .filter_map(|field| field.field(field!(rust "name")))
        .map(|field| text(field, source).to_owned())
        .collect();
    Some(fields)
}
fn derives_equality(definition: Node<'_>, source: Code<'_>) -> bool {
    let mut sibling = definition.prev_named_sibling();
    while let Some(previous) = sibling.filter(|node| {
        matches!(
            node.node_name(),
            node!(rust "attribute_item") | node!(rust "line_comment") | node!(rust "block_comment")
        )
    }) {
        let derived = previous
            .named_child(0)
            .is_some_and(|attribute| derives_partial_eq(attribute, source));
        if derived {
            return true;
        }
        sibling = previous.prev_named_sibling();
    }
    false
}
fn derives_partial_eq(attribute: Node<'_>, source: Code<'_>) -> bool {
    let derive = attribute.node_name() == node!(rust "attribute")
        && attribute
            .named_child(0)
            .is_some_and(|path| text(path, source) == "derive");
    let arguments = attribute.field(field!(rust "arguments"));
    derive
        && arguments.is_some_and(|arguments| {
            descendants(arguments).into_iter().any(|token| {
                token.node_name() == node!(rust "identifier") && text(token, source) == "PartialEq"
            })
        })
}
