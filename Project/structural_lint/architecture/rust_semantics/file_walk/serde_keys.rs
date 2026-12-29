use crate::structural_lint::architecture::rust_semantics::syntax_reading::{string, written};
use syntax::{NodeOrToken, SyntaxElement, SyntaxKind, SyntaxNode, TextRange};

const FLAGS: [&str; 5] = [
    "default",
    "deny_unknown_fields",
    "flatten",
    "skip_deserializing",
    "untagged",
];
const LABELS: [&str; 3] = ["rename", "rename_all", "alias"];
const CALLBACKS: [&str; 4] = [
    "default",
    "skip_serializing_if",
    "deserialize_with",
    "serialize_with",
];
const OF_THE_TYPE: &str = "Self::";

pub(super) enum SerdeKey {
    Names { path: String, range: TextRange },
    Unknown(TextRange),
}

pub(super) fn serde_keys(tokens: &SyntaxNode) -> Vec<SerdeKey> {
    let inside = tokens.children_with_tokens().filter(|part| match part {
        NodeOrToken::Node(_) => true,
        NodeOrToken::Token(token) => written(token) && !bracket(token.kind()),
    });
    let inside = Vec::from_iter(inside);
    let groups = inside.split(|part| part.kind() == SyntaxKind::COMMA);
    let groups = groups.filter(|group| !group.is_empty());
    let whole = tokens.text_range();
    groups.filter_map(|group| key(group, whole)).collect()
}

fn bracket(kind: SyntaxKind) -> bool {
    matches!(kind, SyntaxKind::L_PAREN | SyntaxKind::R_PAREN)
}

fn key(group: &[SyntaxElement], whole: TextRange) -> Option<SerdeKey> {
    let words = Vec::from_iter(group.iter().map(NodeOrToken::as_token));
    match words.as_slice() {
        [Some(key)] if FLAGS.contains(&key.text()) => None,
        [Some(key), Some(equals), Some(value)] if equals.kind() == SyntaxKind::EQ => {
            let range = value.text_range();
            match string(value) {
                Some(path) if CALLBACKS.contains(&key.text()) => {
                    let of_the_type = path.trim_start().starts_with(OF_THE_TYPE);
                    (!of_the_type).then_some(SerdeKey::Names { path, range })
                }
                Some(_) if LABELS.contains(&key.text()) => None,
                Some(_) | None => Some(SerdeKey::Unknown(whole)),
            }
        }
        _ => Some(SerdeKey::Unknown(whole)),
    }
}
