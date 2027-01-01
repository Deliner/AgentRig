use super::code_paths::{space, start};
use crate::structural_lint::architecture::rust_semantics::{
    meaning::EDITION,
    syntax_reading::{string, written},
};
use hir_def::per_ns::Namespace;
use syntax::{
    AstNode, NodeOrToken, SourceFile, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken,
    TextRange, ast,
};

const ALONE: [&str; 12] = [
    "borrow",
    "default",
    "deny_unknown_fields",
    "field_identifier",
    "flatten",
    "other",
    "skip",
    "skip_deserializing",
    "skip_serializing",
    "transparent",
    "untagged",
    "variant_identifier",
];
const DIRECTIONS: [&str; 2] = ["deserialize", "serialize"];

pub(super) enum SerdeKey {
    Names(SerdeName),
    Unknown(TextRange),
}

pub(super) struct SerdeName {
    pub path: ast::Path,
    pub range: TextRange,
    pub space: Namespace,
}

#[derive(Clone, Copy)]
enum Held {
    Words,
    Function,
    Type,
    Bounds,
}

impl Held {
    fn by(key: &str) -> Option<Self> {
        match key {
            "alias" | "borrow" | "content" | "expecting" | "rename" | "rename_all"
            | "rename_all_fields" | "tag" => Some(Self::Words),
            "default"
            | "deserialize_with"
            | "getter"
            | "serialize_with"
            | "skip_serializing_if" => Some(Self::Function),
            "crate" | "from" | "into" | "remote" | "try_from" | "with" => Some(Self::Type),
            "bound" => Some(Self::Bounds),
            _ => None,
        }
    }

    fn may_differ(self) -> bool {
        match self {
            Self::Words | Self::Bounds => true,
            Self::Function | Self::Type => false,
        }
    }

    fn names(self, value: &SyntaxToken) -> Option<Vec<SerdeKey>> {
        let text = string(value)?;
        let paths = match self {
            Self::Words => Vec::new(),
            Self::Function => function_paths(&text)?,
            Self::Type => paths_in(&format!("type Held = {text};")),
            Self::Bounds => paths_in(&format!("fn held() where {text} {{}}")),
        };
        let range = value.text_range();
        let names = paths.into_iter().map(|path| {
            SerdeKey::Names(SerdeName {
                space: space(&path),
                path,
                range,
            })
        });
        Some(names.collect())
    }
}

pub(super) fn serde_keys(tokens: &SyntaxNode) -> Vec<SerdeKey> {
    let keys = groups(tokens).into_iter().flat_map(|group| {
        let unknown = || vec![SerdeKey::Unknown(tokens.text_range())];
        key(&group).unwrap_or_else(unknown)
    });
    keys.collect()
}

fn groups(tokens: &SyntaxNode) -> Vec<Vec<SyntaxElement>> {
    let inside = tokens.children_with_tokens().filter(|part| match part {
        NodeOrToken::Node(_) => true,
        NodeOrToken::Token(token) => written(token) && !bracket(token.kind()),
    });
    let inside = Vec::from_iter(inside);
    let groups = inside.split(|part| part.kind() == SyntaxKind::COMMA);
    let groups = groups.filter(|group| !group.is_empty());
    groups.map(Vec::from).collect()
}

fn bracket(kind: SyntaxKind) -> bool {
    matches!(kind, SyntaxKind::L_PAREN | SyntaxKind::R_PAREN)
}

fn key(group: &[SyntaxElement]) -> Option<Vec<SerdeKey>> {
    match group {
        [NodeOrToken::Token(key)] => ALONE.contains(&key.text()).then(Vec::new),
        [NodeOrToken::Token(key), NodeOrToken::Node(each)] => {
            let held = Held::by(key.text()).filter(|held| held.may_differ())?;
            let each = groups(each).into_iter().map(|group| {
                let (direction, value) = assigned(&group)?;
                let known = DIRECTIONS.contains(&direction.text());
                known.then(|| held.names(value)).flatten()
            });
            let each = each.collect::<Option<Vec<_>>>()?;
            Some(each.into_iter().flatten().collect())
        }
        _ => {
            let (key, value) = assigned(group)?;
            Held::by(key.text())?.names(value)
        }
    }
}

fn assigned(group: &[SyntaxElement]) -> Option<(&SyntaxToken, &SyntaxToken)> {
    match group {
        [
            NodeOrToken::Token(key),
            NodeOrToken::Token(equals),
            NodeOrToken::Token(value),
        ] if equals.kind() == SyntaxKind::EQ => Some((key, value)),
        _ => None,
    }
}

fn function_paths(text: &str) -> Option<Vec<ast::Path>> {
    let paths = paths_in(&format!("const HELD: () = {text};"));
    (!paths.is_empty()).then_some(paths)
}

fn paths_in(source: &str) -> Vec<ast::Path> {
    let file = SourceFile::parse(source, EDITION).tree();
    let paths = file.syntax().descendants().filter_map(ast::Path::cast);
    let mut whole = Vec::from_iter(paths.filter(|path| path.parent_path().is_none()));
    let starts = Vec::from_iter(whole.iter().filter_map(start));
    whole.retain(|path| !starts.contains(path));
    whole
}
