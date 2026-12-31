use super::name_tree::NameTree;
use crate::structural_lint::architecture::rust_semantics::meaning::EDITION;
use syntax::{AstNode, NodeOrToken, SourceFile, SyntaxKind, SyntaxToken};

const NAMING: [SyntaxKind; 4] = [
    SyntaxKind::IDENT,
    SyntaxKind::CRATE_KW,
    SyntaxKind::SELF_KW,
    SyntaxKind::SUPER_KW,
];
const DECLARING: [SyntaxKind; 5] = [
    SyntaxKind::MOD_KW,
    SyntaxKind::FN_KW,
    SyntaxKind::ENUM_KW,
    SyntaxKind::STRUCT_KW,
    SyntaxKind::TRAIT_KW,
];

fn is_in_a_text(token: &SyntaxToken) -> bool {
    let around = token.parent();
    around.is_some_and(|around| around.kind() == SyntaxKind::TOKEN_TREE)
}

pub(super) fn word(token: &SyntaxToken) -> &str {
    token.text().trim_prefix("r#")
}

fn is_in_a_string(token: &SyntaxToken, name: &str) -> bool {
    let may_name = token.kind() == SyntaxKind::STRING && is_in_a_text(token);
    let mut words = token
        .text()
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_');
    may_name && words.any(|word| word == name)
}

pub enum Begins {
    Nothing,
    APath,
    AGlobalPath,
}

pub struct Tokens {
    pub file: SourceFile,
    pub all: Vec<SyntaxToken>,
}

impl Tokens {
    pub fn of(text: &str) -> Self {
        let file = SourceFile::parse(text, EDITION).tree();
        let tokens = file.syntax().descendants_with_tokens();
        let tokens = tokens.filter_map(NodeOrToken::into_token);
        Self {
            all: tokens.filter(|token| !token.kind().is_trivia()).collect(),
            file,
        }
    }

    pub fn modules(&self) -> impl Iterator<Item = String> {
        let pairs = self.all.windows(2).filter_map(|pair| match pair {
            [declares, name] if declares.kind() == SyntaxKind::MOD_KW => Some(name),
            _ => None,
        });
        pairs.map(|name| name.text().to_owned())
    }

    pub fn may_take_unseen_names(&self) -> bool {
        let mut pairs = self.all.windows(2);
        pairs.any(|pair| match (pair[0].kind(), pair[1].kind()) {
            (SyntaxKind::COLON2, SyntaxKind::STAR) => true,
            (SyntaxKind::USE_KW, _) => is_in_a_text(&pair[0]),
            _ => false,
        })
    }

    pub fn mentions(&self, name: &str) -> impl Iterator<Item = usize> {
        let words = self.all.iter().enumerate();
        let named = words.filter(move |(at, token)| {
            let before = at.checked_sub(1).and_then(|before| self.kind(before));
            let declared = before.is_some_and(|before| DECLARING.contains(&before));
            let named = word(token) == name || is_in_a_string(token, name);
            named && !declared
        });
        named.map(|(_, token)| usize::from(token.text_range().start()))
    }

    fn kind(&self, at: usize) -> Option<SyntaxKind> {
        self.all.get(at).map(SyntaxToken::kind)
    }

    pub fn begins(&self, at: usize) -> Begins {
        let colons = [1, 2].into_iter().find_map(|length| {
            let colons = at.checked_sub(length)?;
            (self.after_colons(colons) == Some(at)).then_some(colons)
        });
        let before =
            colons.map(|colons| colons.checked_sub(1).and_then(|before| self.kind(before)));
        match before {
            None => Begins::APath,
            Some(Some(before)) if NAMING.contains(&before) => Begins::Nothing,
            Some(_) => Begins::AGlobalPath,
        }
    }

    fn after_colons(&self, at: usize) -> Option<usize> {
        match (self.kind(at), self.kind(at + 1)) {
            (Some(SyntaxKind::COLON2), _) => Some(at + 1),
            (Some(SyntaxKind::COLON), Some(SyntaxKind::COLON)) => Some(at + 2),
            _ => None,
        }
    }

    pub(super) fn follow(&self, tree: &mut NameTree, at: usize) -> usize {
        let Some(next) = self.after_colons(at) else {
            return at;
        };
        match self.kind(next) {
            Some(SyntaxKind::IDENT) => self.name(tree, next),
            Some(SyntaxKind::L_CURLY) => self.group(tree, next + 1),
            Some(SyntaxKind::STAR) => {
                tree.open();
                next + 1
            }
            _ => next,
        }
    }

    fn name(&self, tree: &mut NameTree, at: usize) -> usize {
        match self.all.get(at) {
            Some(name) => self.follow(tree.inner(name.text()), at + 1),
            None => at,
        }
    }

    fn group(&self, tree: &mut NameTree, mut at: usize) -> usize {
        loop {
            at = match self.kind(at) {
                None => return at,
                Some(SyntaxKind::R_CURLY) => return at + 1,
                Some(SyntaxKind::IDENT) => self.name(tree, at),
                Some(SyntaxKind::AS_KW) => at + 2,
                Some(_) => at + 1,
            };
        }
    }
}
