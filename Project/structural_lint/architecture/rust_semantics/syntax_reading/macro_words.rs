use std::iter::successors;
use syntax::{
    AstToken, Direction, NodeOrToken, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, ast,
};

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
const ENDING: [SyntaxKind; 7] = [
    SyntaxKind::IDENT,
    SyntaxKind::CRATE_KW,
    SyntaxKind::SELF_KW,
    SyntaxKind::SELF_TYPE_KW,
    SyntaxKind::SUPER_KW,
    SyntaxKind::R_ANGLE,
    SyntaxKind::R_BRACK,
];
const MODULE_ELSEWHERE: [SyntaxKind; 3] =
    [SyntaxKind::MOD_KW, SyntaxKind::IDENT, SyntaxKind::SEMICOLON];
const BUILD_OUTPUT: &str = "concat!(env!(\"OUT_DIR\"),\"";
pub const MACRO_RULES: &str = "macro_rules";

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

    pub fn declared(&self) -> Vec<&str> {
        let mut in_an_import = false;
        let mut names = Vec::new();
        for (at, word) in self.0.iter().enumerate() {
            let goes_on = in_an_import && word.kind() != SyntaxKind::SEMICOLON;
            in_an_import = goes_on || word.kind() == SyntaxKind::USE_KW;
            let before = at.checked_sub(1).and_then(|before| self.0.get(before));
            let declares = before.is_some_and(|before| DECLARING.contains(&before.text()));
            let declared = declares && !self.points(at - 1);
            let imported = in_an_import && self.ends_an_import(at + 1);
            let gives_a_name = declared || imported;
            if gives_a_name {
                names.push(plain(word));
            }
        }
        names
    }

    fn points(&self, at: usize) -> bool {
        let word = matches!(
            self.kind(at),
            Some(SyntaxKind::MUT_KW | SyntaxKind::CONST_KW)
        );
        let before = at.checked_sub(1).and_then(|before| self.0.get(before));
        let sign = before.is_some_and(|before| {
            let raw = before.text() == "raw";
            raw || matches!(
                before.kind(),
                SyntaxKind::AMP | SyntaxKind::STAR | SyntaxKind::LIFETIME_IDENT
            )
        });
        word && sign
    }

    pub fn macros(&self) -> impl Iterator<Item = &str> {
        let three = self.0.windows(3).filter_map(|three| match three {
            [maker, bang, name] if bang.kind() == SyntaxKind::BANG => {
                (maker.text() == MACRO_RULES).then_some(name)
            }
            _ => None,
        });
        three.map(plain)
    }

    pub fn modules_elsewhere(&self) -> impl Iterator<Item = &SyntaxToken> {
        let three = self.0.windows(MODULE_ELSEWHERE.len());
        let lines = three.filter(|three| {
            let kinds = three.iter().map(SyntaxToken::kind);
            kinds.eq(MODULE_ELSEWHERE)
        });
        lines.filter_map(|line| line.first())
    }

    fn ends_an_import(&self, at: usize) -> bool {
        matches!(
            self.kind(at),
            Some(SyntaxKind::SEMICOLON | SyntaxKind::COMMA | SyntaxKind::R_CURLY)
        )
    }

    pub fn listed(&self) -> impl Iterator<Item = &str> {
        let entries = self.0.iter().enumerate().filter(|(at, _)| {
            let before = at.checked_sub(1).is_none_or(|before| self.parts(before));
            before && self.ends_an_entry(at + 1)
        });
        entries.map(|(_, word)| plain(word))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn path_at(&self, start: usize) -> Option<Vec<usize>> {
        let starts = self.starts(start);
        starts.then(|| successors(Some(start), |name| self.next_name(name + 1)).collect())
    }

    fn next_name(&self, end: usize) -> Option<usize> {
        let next = self.behind_colons(end)?;
        let next = match self.kind(next) {
            Some(SyntaxKind::L_ANGLE) => self.behind_colons(self.closing(next)? + 1)?,
            _ => next,
        };
        self.names(next).then_some(next)
    }

    fn closing(&self, open: usize) -> Option<usize> {
        let group = self.0[open].parent();
        let mut beside = (open..self.0.len()).filter(|at| self.0[*at].parent() == group);
        let mut depth = 0;
        beside.find(|at| {
            depth += self.angle(*at);
            depth == 0
        })
    }

    pub(super) fn words(&self, places: &[usize]) -> Vec<SyntaxToken> {
        places.iter().map(|at| self.0[*at].clone()).collect()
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

    pub(super) fn opens_everything(&self, end: usize) -> bool {
        let Some(next) = self.behind_colons(end) else {
            return false;
        };
        let listed = self.kind(next) == Some(SyntaxKind::L_CURLY);
        let list = listed.then(|| self.0[next].parent());
        let mut beside = (next..self.0.len()).filter(|at| match &list {
            Some(list) => self.0[*at].parent() == *list,
            None => *at == next,
        });
        beside.any(|at| self.kind(at) == Some(SyntaxKind::STAR))
    }

    pub(super) fn follows_colons(&self, at: usize) -> bool {
        self.before_colons(at).is_some()
    }

    pub(super) fn names_in_a_list(&self, start: usize) -> bool {
        let before = start.checked_sub(1).and_then(|before| self.kind(before));
        let itself = self.kind(start) == Some(SyntaxKind::SELF_KW);
        !itself && before != Some(SyntaxKind::AS_KW)
    }

    pub fn only_word(&self) -> Option<&SyntaxToken> {
        let words = self.0.iter();
        let words = words.filter(|token| !AROUND.contains(&token.kind()));
        match Vec::from_iter(words).as_slice() {
            [only] => Some(only),
            _ => None,
        }
    }

    pub fn literal(&self) -> Option<String> {
        self.only_word().and_then(string)
    }

    pub fn build_output(&self) -> bool {
        let text = String::from_iter(self.0.iter().map(SyntaxToken::text));
        text.trim_start_matches(['(', '[', '{'])
            .starts_with(BUILD_OUTPUT)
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

    pub(super) fn word(&self, at: usize) -> Option<&str> {
        self.0.get(at).map(plain)
    }

    pub(super) fn kind(&self, at: usize) -> Option<SyntaxKind> {
        self.0.get(at).map(SyntaxToken::kind)
    }

    fn names(&self, at: usize) -> bool {
        self.kind(at).is_some_and(|kind| NAMING.contains(&kind))
    }

    fn starts(&self, at: usize) -> bool {
        let back = |steps: usize| self.kind(at.checked_sub(steps)?);
        let of_another = match (back(1), back(2)) {
            (Some(SyntaxKind::DOT), Some(SyntaxKind::DOT)) => false,
            (Some(SyntaxKind::DOT | SyntaxKind::POUND), _)
            | (Some(SyntaxKind::IN_KW), Some(SyntaxKind::L_PAREN)) => true,
            (Some(SyntaxKind::DOLLAR), _) => self.kind(at) != Some(SyntaxKind::CRATE_KW),
            _ => self.continues(at),
        };
        self.names(at) && !of_another
    }

    fn continues(&self, at: usize) -> bool {
        let Some(colons) = self.before_colons(at) else {
            let repeated = self.repeated_before(at);
            return repeated.is_some_and(|end| self.before_colons(end).is_some());
        };
        let back = |steps: usize| self.kind(colons.checked_sub(steps)?);
        let follows = match (back(1), back(2)) {
            (Some(SyntaxKind::R_ANGLE), Some(SyntaxKind::EQ | SyntaxKind::MINUS)) => false,
            (Some(SyntaxKind::R_ANGLE), _) => return self.ends_a_type(colons - 1),
            (Some(SyntaxKind::STAR), Some(SyntaxKind::COLON | SyntaxKind::COLON2)) => true,
            (before, _) => {
                let ends = before.is_some_and(|before| ENDING.contains(&before));
                ends || self.repeated_before(colons).is_some()
            }
        };
        follows && !self.begins_apart(colons)
    }

    fn ends_a_type(&self, close: usize) -> bool {
        let group = self.0[close].parent();
        let mut beside = (0..=close).rev().filter(|at| self.0[*at].parent() == group);
        let mut depth = 0;
        let open = beside.find(|at| {
            depth += self.angle(*at);
            depth == 0
        });
        let begins_apart = self.begins_apart(close + 1);
        open.is_some_and(|open| match open.checked_sub(1) {
            Some(before) => {
                let compares = begins_apart && self.is_a_spaced_operand(before);
                !compares && !self.binds(before)
            }
            None => true,
        })
    }

    fn binds(&self, at: usize) -> bool {
        matches!(
            self.kind(at),
            Some(SyntaxKind::IMPL_KW | SyntaxKind::FOR_KW)
        )
    }

    fn is_a_spaced_operand(&self, at: usize) -> bool {
        let is_operand = self.kind(at).is_some_and(|kind| {
            let closes = matches!(kind, SyntaxKind::R_PAREN | SyntaxKind::R_BRACK);
            closes || kind.is_literal() || self.names(at)
        });
        is_operand && self.gap(at)
    }

    fn gap(&self, before: usize) -> bool {
        let next = self.0.get(before + 1).map(SyntaxToken::text_range);
        let end = self.0[before].text_range().end();
        next.is_some_and(|next| next.start() > end)
    }

    pub(super) fn angle(&self, at: usize) -> i32 {
        let before = at.checked_sub(1).and_then(|before| self.kind(before));
        match (self.kind(at), before) {
            (Some(SyntaxKind::R_ANGLE), Some(SyntaxKind::EQ | SyntaxKind::MINUS)) => 0,
            (Some(SyntaxKind::R_ANGLE), _) => 1,
            (Some(SyntaxKind::L_ANGLE), _) => -1,
            _ => 0,
        }
    }

    fn repeated_before(&self, at: usize) -> Option<usize> {
        let sign = at.checked_sub(1)?;
        let end = sign.checked_sub(1)?;
        let repeats = matches!(
            self.kind(sign),
            Some(SyntaxKind::STAR | SyntaxKind::PLUS | SyntaxKind::QUESTION)
        );
        let group = self.0[end].parent()?;
        let ends = group.last_token().as_ref() == Some(&self.0[end]);
        let before = group.siblings_with_tokens(Direction::Prev).skip(1);
        let mut before = before.filter(|part| !part.kind().is_trivia());
        let opened = matches!(
            before.next()?.kind(),
            SyntaxKind::DOLLAR | SyntaxKind::POUND
        );
        (repeats && ends && opened).then_some(end)
    }

    fn begins_apart(&self, colons: usize) -> bool {
        let word = colons.checked_sub(1).and_then(|word| self.kind(word));
        let is_never_alone = matches!(
            word,
            Some(SyntaxKind::CRATE_KW | SyntaxKind::SELF_KW | SyntaxKind::SUPER_KW)
        );
        let before = colons.checked_sub(1).is_some_and(|before| self.gap(before));
        let last = match self.kind(colons) {
            Some(SyntaxKind::COLON) => colons + 1,
            _ => colons,
        };
        before && !is_never_alone && !self.gap(last)
    }

    pub(super) fn is_global(&self, start: usize) -> bool {
        self.starts(start) && self.before_colons(start).is_some()
    }

    fn behind_colons(&self, at: usize) -> Option<usize> {
        let next = match (self.kind(at), self.kind(at + 1)) {
            (Some(SyntaxKind::COLON2), _) => at + 1,
            (Some(SyntaxKind::COLON), Some(SyntaxKind::COLON)) => at + 2,
            _ => return None,
        };
        (!self.begins_apart(at)).then_some(next)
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

pub fn spaced(parts: &[SyntaxElement]) -> String {
    let tokens = parts.iter().flat_map(|part| match part {
        NodeOrToken::Node(group) => {
            let inside = group.descendants_with_tokens();
            inside.filter_map(NodeOrToken::into_token).collect()
        }
        NodeOrToken::Token(token) => vec![token.clone()],
    });
    let mut text = String::new();
    for token in tokens {
        let word = |character: char| character.is_alphanumeric() || "_'\"".contains(character);
        let joined = text.ends_with(word) && token.text().starts_with(word);
        if joined {
            text.push(' ');
        }
        text.push_str(token.text());
    }
    text
}

pub fn plain(token: &SyntaxToken) -> &str {
    token.text().trim_prefix("r#")
}

pub fn string(token: &SyntaxToken) -> Option<String> {
    let text = ast::String::cast(token.clone())?;
    text.value().ok().map(|text| text.into_owned())
}
