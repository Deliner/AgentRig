use super::stand::{Stand, braced};
use crate::structural_lint::architecture::extraction::references::{Made, MadeName};
use grammar_names::{Syntax, node};
use tree_sitter::Node;

// DECISION: D105
#[derive(Clone)]
pub(super) enum Role {
    Items,
    Code,
    Function,
    Body,
    Variants(String),
    Pattern(Made),
}

impl Role {
    fn lists_items(&self) -> bool {
        match self {
            Self::Items | Self::Code | Self::Function => true,
            Self::Body | Self::Variants(_) | Self::Pattern(_) => false,
        }
    }

    pub(super) fn takes_arguments(&self) -> bool {
        match self {
            Self::Items | Self::Code => true,
            Self::Function | Self::Body | Self::Variants(_) | Self::Pattern(_) => false,
        }
    }

    pub(super) fn lists_only_items(&self) -> bool {
        match self {
            Self::Items => true,
            Self::Code | Self::Function | Self::Body | Self::Variants(_) | Self::Pattern(_) => {
                false
            }
        }
    }

    pub(super) fn lists_code(&self) -> bool {
        match self {
            Self::Code | Self::Function => true,
            Self::Items | Self::Body | Self::Variants(_) | Self::Pattern(_) => false,
        }
    }
}

#[derive(Default)]
enum Said {
    #[default]
    Nothing,
    Code,
    Variants(String),
    Pattern(Made),
}

#[derive(Default)]
pub(super) struct Passed {
    said: Said,
    item: bool,
}

impl Passed {
    pub(super) fn meet(&mut self, stand: &Stand<'_, '_>) {
        let Some(token) = stand.token() else {
            return;
        };
        self.item |= matches!(
            token.node_name(),
            node!(rust "impl")
                | node!(rust "fn")
                | node!(rust "struct")
                | node!(rust "enum")
                | node!(rust "union")
                | node!(rust "trait")
                | node!(rust "type")
                | node!(rust "const")
                | node!(rust "static")
        );
        let said = match (token.node_name(), &self.said) {
            (node!(rust "fn") | node!(rust "=") | node!(rust "=>"), _)
            | (node!(rust ":"), Said::Pattern(_)) => Said::Code,
            (node!(rust "enum"), _) => Said::Variants(match stand.text(stand.after()) {
                variable if variable.starts_with('$') => String::new(),
                name => name,
            }),
            (node!(rust "let"), _) => Said::Pattern(reach(stand)),
            (node!(rust "for"), _) if !self.item => Said::Pattern(Made::Inside),
            (node!(rust "identifier"), Said::Pattern(_)) if stand.source.text(token) == "in" => {
                Said::Code
            }
            _ => return,
        };
        self.said = said;
    }

    pub(super) fn leave(&mut self, token: Node<'_>) {
        let ended = braced(token) || token.node_name() == node!(rust ";");
        if ended {
            *self = Self::default();
        }
    }

    pub(super) fn within(&self, holder: &Role, stand: &Stand<'_, '_>) -> Role {
        let braces = stand.token().is_some_and(braced);
        let before = stand.before().map(|before| before.node_name());
        let named = matches!(before, Some(node!(rust "identifier") | node!(rust "!")));
        let body = braces && self.item;
        let block = braces && !named;
        match (&self.said, holder) {
            (Said::Pattern(made), _) => Role::Pattern(*made),
            (Said::Code, Role::Function | Role::Body) => Role::Function,
            (Said::Code, _) if body => Role::Function,
            (_, Role::Body | Role::Variants(_)) => Role::Body,
            (Said::Variants(owner), _) if body => Role::Variants(owner.clone()),
            _ if body => Role::Body,
            (_, Role::Function) => Role::Function,
            (Said::Code, _) => Role::Code,
            _ if block => Role::Code,
            _ => holder.clone(),
        }
    }

    pub(super) fn made(&self, holder: &Role, stand: &Stand<'_, '_>) -> Option<MadeName> {
        let name = stand.text(stand.token());
        if let Some(made) = stand.as_an_item() {
            return holder.lists_items().then_some(MadeName { name, made });
        }
        match (holder, &self.said) {
            (Role::Variants(owner), _) if stand.as_a_variant() => Some(MadeName {
                name: format!("{owner}::{name}"),
                made: Made::Variant,
            }),
            (_, Said::Pattern(made)) | (Role::Pattern(made), _) if stand.as_a_binding() => {
                Some(MadeName { name, made: *made })
            }
            _ if stand.as_a_closure_parameter() => Some(MadeName {
                name,
                made: Made::Inside,
            }),
            _ => None,
        }
    }
}

fn reach(stand: &Stand<'_, '_>) -> Made {
    let asked = stand.before().is_some_and(|before| {
        matches!(
            before.node_name(),
            node!(rust "if") | node!(rust "while") | node!(rust "&&") | node!(rust "||")
        )
    });
    match stand.pieces.depth() {
        0 if !asked => Made::Local,
        _ => Made::Inside,
    }
}
