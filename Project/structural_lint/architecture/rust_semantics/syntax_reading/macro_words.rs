use syntax::{AstToken, NodeOrToken, SyntaxKind, SyntaxNode, SyntaxToken, ast};

const AROUND: [SyntaxKind; 7] = [
    SyntaxKind::L_PAREN,
    SyntaxKind::R_PAREN,
    SyntaxKind::L_BRACK,
    SyntaxKind::R_BRACK,
    SyntaxKind::L_CURLY,
    SyntaxKind::R_CURLY,
    SyntaxKind::COMMA,
];
const DECLARING: [&str; 12] = [
    "const", "enum", "fn", "let", "mod", "mut", "ref", "static", "struct", "trait", "type", "union",
];
const NAMING: [SyntaxKind; 4] = [
    SyntaxKind::IDENT,
    SyntaxKind::CRATE_KW,
    SyntaxKind::SELF_KW,
    SyntaxKind::SUPER_KW,
];
const ENDING: [SyntaxKind; 5] = [
    SyntaxKind::IDENT,
    SyntaxKind::CRATE_KW,
    SyntaxKind::SELF_KW,
    SyntaxKind::SUPER_KW,
    SyntaxKind::R_ANGLE,
];
const BUILD_OUTPUT: &str = "concat!(env!(\"OUT_DIR\"),\"";

pub struct MacroWords(Vec<SyntaxToken>);

impl MacroWords {
    pub fn of(tokens: &SyntaxNode) -> Self {
        let tokens = tokens.descendants_with_tokens();
        let tokens = tokens.filter_map(NodeOrToken::into_token);
        Self::from_tokens(tokens.filter(written).collect())
    }

    pub fn from_tokens(tokens: Vec<SyntaxToken>) -> Self {
        Self(tokens)
    }

    pub fn declare(&self, name: &str) -> bool {
        self.places(name).any(|at| {
            let before = at.checked_sub(1).and_then(|before| self.0.get(before));
            let declared = before.is_some_and(|before| DECLARING.contains(&before.text()));
            declared || self.imported(at)
        })
    }

    fn imported(&self, at: usize) -> bool {
        let line = self.0.iter().take(at).rev();
        let mut line = line.take_while(|token| token.kind() != SyntaxKind::SEMICOLON);
        let ends = matches!(
            self.kind(at + 1),
            Some(SyntaxKind::SEMICOLON | SyntaxKind::COMMA | SyntaxKind::R_CURLY)
        );
        ends && line.any(|token| token.kind() == SyntaxKind::USE_KW)
    }

    pub fn list(&self, name: &str) -> bool {
        self.places(name).any(|at| {
            let before = at.checked_sub(1).is_none_or(|before| self.parts(before));
            before && self.ends_an_entry(at + 1)
        })
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn path_at(&self, start: usize) -> Option<&[SyntaxToken]> {
        let starts = self.starts(start);
        let mut last = start;
        while let Some(next) = self.after_colons(last + 1) {
            last = next;
        }
        starts.then(|| &self.0[start..=last])
    }

    pub fn called(&self, end: usize) -> bool {
        let unequal = self.kind(end + 1) == Some(SyntaxKind::EQ);
        self.kind(end) == Some(SyntaxKind::BANG) && !unequal
    }

    pub fn assigned(&self, end: usize) -> bool {
        let next = self.kind(end + 1);
        self.kind(end) == Some(SyntaxKind::EQ) && next != Some(SyntaxKind::EQ)
    }

    pub fn leads(&self, end: usize) -> bool {
        let next = self.behind_colons(end);
        next.is_some_and(|next| self.kind(next) != Some(SyntaxKind::L_ANGLE))
    }

    pub(super) fn opens_a_list(&self, end: usize) -> bool {
        let next = self.behind_colons(end);
        next.is_some_and(|next| self.kind(next) == Some(SyntaxKind::L_CURLY))
    }

    pub(super) fn follows_colons(&self, at: usize) -> bool {
        self.before_colons(at).is_some()
    }

    pub(super) fn names_in_a_list(&self, start: usize) -> bool {
        let before = start.checked_sub(1).and_then(|before| self.kind(before));
        let itself = self.kind(start) == Some(SyntaxKind::SELF_KW);
        !itself && before != Some(SyntaxKind::AS_KW)
    }

    pub fn literal(&self) -> Option<String> {
        let words = self.0.iter();
        let words = words.filter(|token| !AROUND.contains(&token.kind()));
        match Vec::from_iter(words).as_slice() {
            [only] => string(only),
            _ => None,
        }
    }

    pub fn build_output(&self) -> bool {
        let text = String::from_iter(self.0.iter().map(SyntaxToken::text));
        text.trim_start_matches(['(', '[', '{'])
            .starts_with(BUILD_OUTPUT)
    }

    fn places(&self, name: &str) -> impl Iterator<Item = usize> {
        let words = self.0.iter().enumerate();
        let places = words.filter(move |(_, word)| plain(word) == name);
        places.map(|(at, _)| at)
    }

    fn parts(&self, at: usize) -> bool {
        self.kind(at).is_none_or(|kind| {
            AROUND.contains(&kind) || matches!(kind, SyntaxKind::SEMICOLON | SyntaxKind::PUB_KW)
        })
    }

    fn ends_an_entry(&self, at: usize) -> bool {
        match (self.kind(at), self.kind(at + 1)) {
            (Some(SyntaxKind::COLON), next) => next != Some(SyntaxKind::COLON),
            (Some(SyntaxKind::EQ), next) => next == Some(SyntaxKind::R_ANGLE),
            (Some(SyntaxKind::FAT_ARROW), _) => true,
            (Some(SyntaxKind::L_PAREN | SyntaxKind::L_BRACK), _) => false,
            _ => self.parts(at),
        }
    }

    pub(super) fn kind(&self, at: usize) -> Option<SyntaxKind> {
        self.0.get(at).map(SyntaxToken::kind)
    }

    fn names(&self, at: usize) -> bool {
        self.kind(at).is_some_and(|kind| NAMING.contains(&kind))
    }

    fn starts(&self, at: usize) -> bool {
        let before = at.checked_sub(1).and_then(|before| self.kind(before));
        match before {
            Some(SyntaxKind::DOT | SyntaxKind::POUND) => false,
            Some(SyntaxKind::DOLLAR) => self.kind(at) == Some(SyntaxKind::CRATE_KW),
            _ => self.names(at) && !self.continues(at),
        }
    }

    fn continues(&self, at: usize) -> bool {
        let Some(colons) = self.before_colons(at) else {
            return false;
        };
        let back = |steps: usize| self.kind(colons.checked_sub(steps)?);
        match (back(1), back(2)) {
            (Some(SyntaxKind::R_ANGLE), Some(SyntaxKind::EQ | SyntaxKind::MINUS)) => false,
            (before, _) => before.is_some_and(|before| ENDING.contains(&before)),
        }
    }

    fn after_colons(&self, at: usize) -> Option<usize> {
        self.behind_colons(at).filter(|next| self.names(*next))
    }

    fn behind_colons(&self, at: usize) -> Option<usize> {
        match (self.kind(at), self.kind(at + 1)) {
            (Some(SyntaxKind::COLON2), _) => Some(at + 1),
            (Some(SyntaxKind::COLON), Some(SyntaxKind::COLON)) => Some(at + 2),
            _ => None,
        }
    }

    fn before_colons(&self, at: usize) -> Option<usize> {
        let back = |steps: usize| self.kind(at.checked_sub(steps)?);
        match (back(1), back(2)) {
            (Some(SyntaxKind::COLON2), _) => Some(at - 1),
            (Some(SyntaxKind::COLON), Some(SyntaxKind::COLON)) => Some(at - 2),
            _ => None,
        }
    }
}

pub fn written(token: &SyntaxToken) -> bool {
    !token.kind().is_trivia()
}

pub fn plain(token: &SyntaxToken) -> &str {
    token.text().trim_prefix("r#")
}

pub fn string(token: &SyntaxToken) -> Option<String> {
    let text = ast::String::cast(token.clone())?;
    text.value().ok().map(|text| text.into_owned())
}
