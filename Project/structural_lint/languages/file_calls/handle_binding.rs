use crate::structural_lint::source_reading::{Code, descendants, text, values};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) struct Binding<'a> {
    pub(super) pattern: Node<'a>,
    pub(super) value: Option<Node<'a>>,
}

impl<'a> Binding<'a> {
    fn of(holder: Node<'a>) -> Option<Self> {
        Some(Self {
            pattern: holder.field(field!(rust "pattern"))?,
            value: holder.field(field!(rust "value")),
        })
    }

    fn precedes(&self, name: Node<'_>) -> bool {
        self.value
            .unwrap_or(self.pattern)
            .end_byte()
            .max(self.pattern.end_byte())
            <= name.start_byte()
    }

    fn of_parameters(function: Node<'a>) -> Vec<Self> {
        function
            .field(field!(rust "parameters"))
            .map(values)
            .unwrap_or_default()
            .into_iter()
            .map(|parameter| Self {
                pattern: parameter.field(field!(rust "pattern")).unwrap_or(parameter),
                value: None,
            })
            .collect()
    }

    fn of_arm(arm: Node<'a>) -> Option<Self> {
        let choice = arm.parent().and_then(|arms| arms.parent());
        Some(Self {
            pattern: arm.field(field!(rust "pattern"))?.child(0)?,
            value: choice.and_then(|choice| choice.field(field!(rust "value"))),
        })
    }
}

pub(super) fn binding<'a>(name: Node<'a>, source: Code<'_>) -> Option<Binding<'a>> {
    let mut inner = name;
    while let Some(outer) = inner.parent() {
        let bound = bindings(outer, name.start_byte())
            .into_iter()
            .filter(|binding| binding.precedes(name))
            .filter(|binding| mentions(binding.pattern, text(name, source), source))
            .max_by_key(|binding| binding.pattern.start_byte());
        let found = bound.is_some();
        if found {
            return bound.map(|binding| {
                let whole = binds(binding.pattern, text(name, source), source);
                let value = binding.value.filter(|_| whole);
                Binding { value, ..binding }
            });
        }
        let whole = outer.node_name() == node!(rust "function_item");
        if whole {
            return None;
        }
        inner = outer;
    }
    None
}

pub(super) fn is_local(name: Node<'_>, source: Code<'_>) -> bool {
    let parameters = std::iter::successors(Some(name), |inner| inner.parent())
        .find(|outer| outer.node_name() == node!(rust "function_item"))
        .map(Binding::of_parameters)
        .unwrap_or_default();
    let given = parameters
        .iter()
        .any(|parameter| mentions(parameter.pattern, text(name, source), source));
    given || binding(name, source).is_some()
}

fn bindings(scope: Node<'_>, place: usize) -> Vec<Binding<'_>> {
    let otherwise = scope
        .field(field!(rust "alternative"))
        .is_some_and(|other| other.byte_range().contains(&place));
    let holders = match scope.node_name() {
        node!(rust "block") => values(scope)
            .into_iter()
            .filter(|item| item.node_name() == node!(rust "let_declaration"))
            .filter(|item| item.end_byte() <= place)
            .collect(),
        node!(rust "if_expression") | node!(rust "while_expression") if !otherwise => scope
            .field(field!(rust "condition"))
            .map(descendants)
            .unwrap_or_default()
            .into_iter()
            .filter(|item| item.node_name() == node!(rust "let_condition"))
            .collect(),
        node!(rust "for_expression") => {
            let looped = scope
                .field(field!(rust "body"))
                .is_some_and(|body| body.byte_range().contains(&place));
            looped.then_some(scope).into_iter().collect()
        }
        node!(rust "closure_expression") => return Binding::of_parameters(scope),
        node!(rust "match_arm") => return Binding::of_arm(scope).into_iter().collect(),
        _ => Vec::new(),
    };
    holders.into_iter().filter_map(Binding::of).collect()
}

fn mentions(pattern: Node<'_>, name: &str, source: Code<'_>) -> bool {
    descendants(pattern).into_iter().any(|part| {
        matches!(
            part.node_name(),
            node!(rust "identifier") | node!(rust "shorthand_field_identifier")
        ) && text(part, source) == name
    })
}

fn binds(pattern: Node<'_>, name: &str, source: Code<'_>) -> bool {
    let inner = values(pattern);
    match pattern.node_name() {
        node!(rust "tuple_struct_pattern") => inner
            .get(1)
            .is_some_and(|inner| binds(*inner, name, source)),
        node!(rust "mut_pattern") | node!(rust "ref_pattern") => inner
            .last()
            .is_some_and(|inner| binds(*inner, name, source)),
        _ => text(pattern, source) == name,
    }
}
