use super::{macro_words::plain, type_parameters::type_parameters};
use crate::structural_lint::architecture::rust_semantics::meaning::EDITION;
use std::collections::HashSet;
use syntax::{
    AstNode, Direction, NodeOrToken, SourceFile, SyntaxElement, SyntaxKind, SyntaxNode,
    SyntaxToken, TextRange, TextSize, ast,
};

const ITEMS: [&str; 6] = ["enum", "mod", "struct", "trait", "type", "union"];
const HOLDING: [&str; 6] = ["enum", "fn", "impl", "mod", "struct", "trait"];

struct Shift {
    read: TextSize,
    written: TextSize,
}

pub struct TextLine {
    line: ast::Use,
    shifts: Vec<Shift>,
}

impl TextLine {
    pub fn line(&self) -> &ast::Use {
        &self.line
    }

    pub fn written(&self, read: TextRange) -> TextRange {
        TextRange::new(self.offset(read.start()), self.offset(read.end()))
    }

    fn offset(&self, read: TextSize) -> TextSize {
        let shifts = self.shifts.iter().rev();
        let mut before = shifts.filter(|shift| shift.read <= read);
        let last = before.next();
        last.map_or(read, |shift| shift.written + (read - shift.read))
    }
}

pub fn text_lines(group: &SyntaxNode) -> Vec<TextLine> {
    let mut lines = lines_in(group);
    lines.extend(open_groups(group).flat_map(|inner| text_lines(&inner)));
    lines
}

pub fn open_items(group: &SyntaxNode) -> HashSet<String> {
    let mut names = items_in(group);
    names.extend(open_groups(group).flat_map(|inner| open_items(&inner)));
    names
}

fn open_groups(group: &SyntaxNode) -> impl Iterator<Item = SyntaxNode> {
    group.children().filter(|inner| !belongs_to_an_item(inner))
}

fn belongs_to_an_item(group: &SyntaxNode) -> bool {
    let before = group.siblings_with_tokens(Direction::Prev).skip(1);
    let mut head = before.take_while(|part| !ends_an_item(part));
    head.any(|part| {
        let word = part.as_token();
        word.is_some_and(|word| HOLDING.contains(&word.text()))
    })
}

fn ends_an_item(part: &SyntaxElement) -> bool {
    let body = part.as_node().and_then(SyntaxNode::first_token);
    let body = body.is_some_and(|open| open.kind() == SyntaxKind::L_CURLY);
    body || part.kind() == SyntaxKind::SEMICOLON
}

pub fn lines_in(group: &SyntaxNode) -> Vec<TextLine> {
    let parts = parts(group);
    let places = 0..parts.len();
    let places = places.filter(|at| parts[*at].kind() == SyntaxKind::USE_KW);
    places.filter_map(|at| line(&parts, at)).collect()
}

pub fn is_a_module(group: &SyntaxNode) -> bool {
    let before = group.siblings_with_tokens(Direction::Prev).skip(1);
    let before = before.filter(|part| !part.kind().is_trivia());
    let before = Vec::from_iter(before.take(2).map(|part| part.kind()));
    before == [SyntaxKind::IDENT, SyntaxKind::MOD_KW]
}

pub fn own_names_in(group: &SyntaxNode) -> HashSet<String> {
    let mut names = items_in(group);
    names.extend(type_parameters(group));
    names
}

pub fn items_in(group: &SyntaxNode) -> HashSet<String> {
    let parts = parts(group);
    let pairs = parts.iter().zip(parts.iter().skip(1));
    let names = pairs.filter_map(|(word, name)| {
        let name = name.as_token()?;
        let declares = ITEMS.contains(&word.as_token()?.text());
        let declared = declares && name.kind() == SyntaxKind::IDENT;
        declared.then(|| plain(name).to_owned())
    });
    names.collect()
}

fn parts(group: &SyntaxNode) -> Vec<SyntaxElement> {
    let parts = group.children_with_tokens();
    parts.filter(|part| !part.kind().is_trivia()).collect()
}

fn line(parts: &[SyntaxElement], at: usize) -> Option<TextLine> {
    let (before, rest) = parts.split_at(at);
    let opened = match before {
        [.., open, list] if open.kind() == SyntaxKind::PUB_KW && list.as_node().is_some() => 2,
        [.., open] if open.kind() == SyntaxKind::PUB_KW => 1,
        _ => 0,
    };
    let end = rest
        .iter()
        .position(|part| part.kind() == SyntaxKind::SEMICOLON)?;
    let mut text = String::new();
    let mut shifts = Vec::new();
    for token in parts[at - opened..=at + end].iter().flat_map(tokens) {
        shifts.push(Shift {
            read: TextSize::of(text.as_str()),
            written: token.text_range().start(),
        });
        text.push_str(token.text().trim_prefix("$"));
        let is_a_word = token.kind() == SyntaxKind::IDENT || token.kind().is_any_identifier();
        let apart = is_a_word || token.kind().is_keyword(EDITION);
        text.push_str(if apart { " " } else { "" });
    }
    let read = SourceFile::parse(&text, EDITION);
    let sound = read.errors().is_empty();
    let line = read.tree().syntax().children().find_map(ast::Use::cast);
    Some(TextLine {
        line: line.filter(|_| sound)?,
        shifts,
    })
}

fn tokens(part: &SyntaxElement) -> Vec<SyntaxToken> {
    match part {
        NodeOrToken::Node(group) => {
            let all = group.descendants_with_tokens();
            let tokens = all.filter_map(NodeOrToken::into_token);
            tokens.filter(|token| !token.kind().is_trivia()).collect()
        }
        NodeOrToken::Token(token) => vec![token.clone()],
    }
}
