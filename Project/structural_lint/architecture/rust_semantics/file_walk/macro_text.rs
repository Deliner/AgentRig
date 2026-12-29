use super::{
    attribute_words::own_words,
    code_paths::reported,
    macro_calls::EMBEDDING,
    text_scopes::{InText, TextMeaning, TextScopes},
    walk::Walk,
};
use crate::structural_lint::architecture::rust_semantics::{
    meaning::EDITION,
    name_asking::{Reply, WhenMissing, Written},
    name_resolution::written_context,
    syntax_reading::{MacroWords, WrittenPath, written_paths},
};
use hir::{HirFileId, InFile};
use hir_def::per_ns::Namespace;
use hir_expand::mod_path::{ModPath, PathKind};
use syntax::{
    AstNode, Direction, NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, TextRange,
    ast,
};

const CALLED: [Namespace; 1] = [Namespace::Macros];
const LEADS: [Namespace; 1] = [Namespace::Types];
const ANY: [Namespace; 3] = [Namespace::Values, Namespace::Types, Namespace::Macros];

struct Text<'t> {
    file: HirFileId,
    node: &'t SyntaxNode,
    scopes: &'t TextScopes,
}

pub(super) struct TokenPath {
    pub path: ModPath,
    pub group: SyntaxNode,
    pub range: TextRange,
    pub spaces: &'static [Namespace],
}

impl Walk<'_, '_> {
    pub fn text(&mut self, file: HirFileId, tree: &SyntaxNode) {
        self.embedded(file, tree);
        for group in called_groups(tree, &["include"]) {
            if let Some(place) = self.asker.place(file, group.text_range()) {
                let reason = "Rust source include in the text of an unread macro is not analyzed";
                self.asker.note(place, reason.to_owned());
            }
        }
        let scopes = self.text_scopes(file, tree);
        for found in self.token_paths(file, tree) {
            let missing = match found.spaces {
                [Namespace::Macros] => WhenMissing::Report,
                _ => reported(&found.path),
            };
            let text = Text {
                file,
                node: tree,
                scopes: &scopes,
            };
            self.told(text, found, missing);
        }
    }

    pub fn called_inside(&mut self, file: HirFileId, tree: &SyntaxNode) {
        for found in self.token_paths(file, tree) {
            if let [Namespace::Macros] = found.spaces {
                let text = Text {
                    file,
                    node: tree,
                    scopes: &TextScopes::default(),
                };
                self.told(text, found, WhenMissing::StaySilent);
            }
        }
    }

    fn told(&mut self, text: Text<'_>, found: TokenPath, missing: WhenMissing) {
        let Text { file, node, scopes } = text;
        let TokenPath {
            path,
            group,
            range,
            spaces,
        } = found;
        let written = Written {
            file,
            node,
            range,
            path,
            spaces,
            line: None,
        };
        let at = InText {
            scopes,
            group,
            passed: Vec::new(),
        };
        let heard = match self.in_text(&written, &at) {
            TextMeaning::Missing => {
                return self.asker.conclude(&written, Reply::Missing, missing);
            }
            TextMeaning::OfTheText => Vec::new(),
            TextMeaning::Heard(heard) => heard,
        };
        let mut sources = Vec::new();
        for hearing in heard {
            if let Reply::Found(found) = self.asker.reply(&written, hearing) {
                sources.extend(found);
            }
        }
        self.asker
            .conclude(&written, Reply::Found(sources), missing);
    }

    fn embedded(&mut self, file: HirFileId, tree: &SyntaxNode) {
        for group in called_groups(tree, &EMBEDDING) {
            let literal = MacroWords::of(&group).literal().is_some();
            if literal {
                self.resource(file, &group);
            }
        }
    }

    pub fn rules(&mut self, file: HirFileId, rules: &ast::MacroRules) {
        let node = rules.syntax();
        let Some(rules) = rules.token_tree() else {
            return;
        };
        for (index, body) in bodies(rules.syntax()).into_iter().enumerate() {
            let Some(arm) = self.asker.arm(InFile::new(file, node), index) else {
                continue;
            };
            let before = self.asker.set_apart();
            self.body(InFile::new(file, node), &body);
            self.asker.of_the_arm(arm, before);
        }
    }

    fn body(&mut self, rules: InFile<&SyntaxNode>, body: &SyntaxNode) {
        let file = rules.file_id;
        self.embedded(file, body);
        let scopes = self.text_scopes(file, body);
        for found in self.token_paths(file, body) {
            let missing = match (found.path.kind, reported(&found.path)) {
                (PathKind::Crate | PathKind::DollarCrate(_), _) => WhenMissing::Report,
                (_, WhenMissing::Report) => WhenMissing::StaySilent,
                (_, WhenMissing::StaySilent) => continue,
            };
            let text = Text {
                file,
                node: rules.value,
                scopes: &scopes,
            };
            self.told(text, found, missing);
        }
    }

    pub fn token_paths(&self, file: HirFileId, tree: &SyntaxNode) -> Vec<TokenPath> {
        let quoted = called_groups(tree, &["stringify"]);
        let quoted = Vec::from_iter(quoted.iter().map(SyntaxNode::text_range));
        let mut words = own_words(tree);
        words.retain(|word| {
            let mut quoted = quoted.iter();
            !quoted.any(|quoted| quoted.contains_range(word.text_range()))
        });
        let words = MacroWords::from_tokens(words);
        let paths = written_paths(&words).into_iter();
        let paths = paths.filter(|path| path.words.len() > 1 || !words.assigned(path.end));
        let paths = paths.filter_map(|path| {
            let spaces: &[Namespace] = match (words.called(path.end), words.leads(path.end)) {
                (true, _) => &CALLED,
                (false, true) => &LEADS,
                (false, false) => &ANY,
            };
            self.token_path(file, &path, spaces)
        });
        paths.collect()
    }

    fn token_path(
        &self,
        file: HirFileId,
        written: &WrittenPath<'_>,
        spaces: &'static [Namespace],
    ) -> Option<TokenPath> {
        let WrittenPath {
            before_list, words, ..
        } = written;
        let first = words.first()?.text_range();
        let range = first.cover(words.last()?.text_range());
        let text = String::from_iter(words.iter().map(SyntaxToken::text));
        let path = self.read_path(file, &format!("{before_list}{text}"), range)?;
        Some(TokenPath {
            path,
            group: words.first()?.parent()?,
            range,
            spaces,
        })
    }

    pub fn read_path(&self, file: HirFileId, text: &str, range: TextRange) -> Option<ModPath> {
        let line = SourceFile::parse(&format!("use {text};"), EDITION).tree();
        let path = line.syntax().descendants().find_map(ast::Path::cast)?;
        let context = written_context(self.db, file, range);
        let path = ModPath::from_src(self.db, path, &mut |_| context)?;
        let itself = path.segments().is_empty();
        (!itself).then_some(path)
    }
}

fn called_groups(tree: &SyntaxNode, names: &[&str]) -> Vec<SyntaxNode> {
    let groups = tree.descendants().filter(|node| {
        let before = node.siblings_with_tokens(Direction::Prev).skip(1);
        let mut before = before.filter(|part| !part.kind().is_trivia());
        let bang = before.next().map(|part| part.kind()) == Some(SyntaxKind::BANG);
        let name = before.next().and_then(NodeOrToken::into_token);
        let called = name.is_some_and(|name| names.contains(&name.text()));
        bang && called && ast::TokenTree::can_cast(node.kind())
    });
    groups.collect()
}

fn bodies(rules: &SyntaxNode) -> Vec<SyntaxNode> {
    let mut bodies = Vec::new();
    let mut follows = false;
    for part in rules.children_with_tokens() {
        match part {
            NodeOrToken::Node(body) if follows => {
                bodies.push(body);
                follows = false;
            }
            NodeOrToken::Node(_) => {}
            NodeOrToken::Token(token) => {
                let arrow = matches!(token.kind(), SyntaxKind::R_ANGLE | SyntaxKind::FAT_ARROW);
                follows |= arrow;
            }
        }
    }
    bodies
}
