use crate::structural_lint::architecture::rust_semantics::syntax_reading::plain;
use hir_expand::inert_attr_macro::find_builtin_attr_idx;
use intern::Symbol;
use syntax::{NodeOrToken, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

pub(super) const DERIVES: [&str; 2] = ["derive", "derive_const"];
const TOOLS: [&str; 6] = [
    "clippy",
    "diagnostic",
    "miri",
    "rust_analyzer",
    "rustdoc",
    "rustfmt",
];
const KNOWN_MACROS: [&str; 2] = ["std::", "serde::"];
const INSTRUCTIONS: &str = "arm";
const OF_RUSTFMT: &str = "rustfmt_skip";
const GOES_ON: [SyntaxKind; 3] = [SyntaxKind::COLON, SyntaxKind::COLON, SyntaxKind::IDENT];

#[derive(Clone)]
pub(super) struct ItemMacro {
    pub foreign: Option<String>,
}

impl ItemMacro {
    pub fn is_read(&self) -> bool {
        let mut known = KNOWN_MACROS.iter();
        let foreign = self.foreign.as_ref();
        foreign.is_some_and(|path| known.any(|known| path.starts_with(known)))
    }

    pub fn may_own(&self, attribute: &str) -> bool {
        let foreign = self.foreign.as_ref();
        let gives_a_default = foreign.is_some_and(|path| path.ends_with("::Default"));
        let of_default = gives_a_default && attribute == "default";
        of_default || !self.is_read()
    }
}

#[derive(Clone, Copy)]
enum Slot {
    Text,
    Attributes,
    Lints,
    Instructions,
}

impl Slot {
    fn knows(self, names: &[&str]) -> bool {
        let tool = |tool: &&str| TOOLS.contains(tool);
        match (self, names) {
            (Self::Attributes, _) => is_standard(names),
            (Self::Lints, [first, _, ..]) => tool(first),
            (Self::Instructions, [first, _, ..]) => *first == INSTRUCTIONS,
            (Self::Text | Self::Lints | Self::Instructions, _) => false,
        }
    }

    fn opened_by(names: &[&str]) -> Self {
        match names {
            ["cfg_attr" | "unsafe"] => Self::Attributes,
            ["allow" | "deny" | "expect" | "forbid" | "warn"] => Self::Lints,
            ["instruction_set"] => Self::Instructions,
            _ => Self::Text,
        }
    }
}

pub(super) fn is_standard(names: &[&str]) -> bool {
    match names {
        [OF_RUSTFMT] => true,
        [only] => find_builtin_attr_idx(&Symbol::intern(only)).is_some(),
        [tool, ..] => TOOLS.contains(tool),
        [] => false,
    }
}

pub(super) fn own_words(tree: &SyntaxNode) -> Vec<SyntaxToken> {
    let mut words = Vec::new();
    collect(tree, Slot::Text, &mut words);
    words
}

fn collect(tree: &SyntaxNode, slot: Slot, words: &mut Vec<SyntaxToken>) {
    let parts = tree.children_with_tokens();
    let parts = Vec::from_iter(parts.filter(|part| !part.kind().is_trivia()));
    let mut opened = Slot::Text;
    let mut at = 0;
    while let Some(part) = parts.get(at) {
        let (before, rest) = parts.split_at(at);
        let path = match part {
            NodeOrToken::Node(group) => {
                collect(group, entered(before, group, slot).unwrap_or(opened), words);
                opened = Slot::Text;
                at += 1;
                continue;
            }
            NodeOrToken::Token(_) => path(rest),
        };
        let names = path
            .iter()
            .filter(|token| token.kind() != SyntaxKind::COLON);
        let names = Vec::from_iter(names.map(plain));
        let standard = starts_an_entry(before) && slot.knows(&names);
        at += path.len();
        match standard {
            true => opened = Slot::opened_by(&names),
            false => {
                opened = Slot::Text;
                words.extend(path);
            }
        }
    }
}

fn entered(before: &[SyntaxElement], group: &SyntaxNode, slot: Slot) -> Option<Slot> {
    let opening = group.first_token().map(|token| token.kind());
    let kinds = Vec::from_iter(before.iter().rev().take(2).map(|part| part.kind()));
    match (opening, kinds.as_slice()) {
        (Some(SyntaxKind::L_PAREN), [SyntaxKind::POUND | SyntaxKind::DOLLAR, ..]) => Some(slot),
        (Some(SyntaxKind::L_BRACK), [SyntaxKind::POUND, ..])
        | (Some(SyntaxKind::L_BRACK), [SyntaxKind::BANG, SyntaxKind::POUND]) => {
            Some(Slot::Attributes)
        }
        _ => None,
    }
}

fn starts_an_entry(before: &[SyntaxElement]) -> bool {
    let repeated = match before {
        [.., NodeOrToken::Node(group), NodeOrToken::Token(sign)] => {
            let ends = group.last_token().and_then(|last| last.prev_token());
            sign.kind() == SyntaxKind::STAR
                && ends.is_some_and(|end| end.kind() == SyntaxKind::COMMA)
        }
        _ => false,
    };
    repeated
        || before.last().is_none_or(|part| {
            matches!(
                part.kind(),
                SyntaxKind::L_PAREN | SyntaxKind::L_BRACK | SyntaxKind::L_CURLY | SyntaxKind::COMMA
            )
        })
}

fn path(parts: &[SyntaxElement]) -> Vec<SyntaxToken> {
    let mut length = 1;
    while let Some(next) = parts.get(length..length + GOES_ON.len()) {
        let ends_here = next.iter().map(SyntaxElement::kind).ne(GOES_ON);
        if ends_here {
            break;
        }
        length += GOES_ON.len();
    }
    let path = parts.iter().take(length);
    path.filter_map(|part| part.as_token().cloned()).collect()
}
