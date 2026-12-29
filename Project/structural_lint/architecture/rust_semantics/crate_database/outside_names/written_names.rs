use super::{
    name_tree::NameTree,
    stand_in::{other, standard},
};
use crate::structural_lint::architecture::rust_semantics::meaning::{EDITION, Project};
use base_db::CrateName;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use syntax::{AstNode, NodeOrToken, SourceFile, SyntaxKind, SyntaxToken};

const LANGUAGE: [&str; 3] = ["core", "alloc", "std"];
const STANDARD: &str = "std";
const ALWAYS_LINKED: &str = "core";
const DECLARING: [SyntaxKind; 6] = [
    SyntaxKind::MOD_KW,
    SyntaxKind::FN_KW,
    SyntaxKind::ENUM_KW,
    SyntaxKind::STRUCT_KW,
    SyntaxKind::TRAIT_KW,
    SyntaxKind::AS_KW,
];

pub struct WrittenNames {
    standard: NameTree,
    others: BTreeMap<String, NameTree>,
    own_crates: BTreeMap<PathBuf, BTreeSet<String>>,
}

impl WrittenNames {
    pub fn of(project: Project<'_>) -> Self {
        let external = project.external.iter();
        let others = external
            .filter(|name| CrateName::new(name).is_ok())
            .filter(|name| !project.crates.contains_key(*name) && !is_language(name))
            .map(|name| (name.clone(), NameTree::default()));
        let mut written = Self {
            standard: NameTree::default(),
            others: others.collect(),
            own_crates: BTreeMap::new(),
        };
        for (file, text) in project.texts {
            let tokens = Tokens::of(text);
            let named = project.crates.keys().filter(|name| tokens.mention(name));
            let named = BTreeSet::from_iter(named.cloned());
            written.own_crates.insert(file.clone(), named);
            written.read(&tokens);
        }
        for path in project.named {
            written.add(&Vec::from_iter(path.split("::").map(str::to_owned)));
        }
        written
    }

    pub fn add(&mut self, path: &[String]) -> bool {
        let Some((owner, rest)) = path.split_first() else {
            return false;
        };
        let tree = self.tree(owner);
        let fresh = tree.as_ref().is_some_and(|tree| !tree.holds(rest));
        if let Some(tree) = tree {
            tree.add(rest.iter().map(String::as_str));
        }
        fresh
    }

    pub fn mentions(&self, file: &Path, own_crate: &str) -> bool {
        let named = self.own_crates.get(file);
        named.is_some_and(|named| named.contains(own_crate))
    }

    pub fn standard(&self) -> String {
        standard(&self.standard)
    }

    pub fn others(&self) -> impl Iterator<Item = (&String, String)> {
        let crates = BTreeSet::from_iter(self.others.keys().map(String::as_str));
        let others = self.others.iter();
        others.map(move |(name, tree)| (name, other(tree, &crates)))
    }

    fn tree(&mut self, owner: &str) -> Option<&mut NameTree> {
        let language = is_language(owner);
        if language {
            Some(&mut self.standard)
        } else {
            self.others.get_mut(owner)
        }
    }

    fn read(&mut self, tokens: &Tokens) {
        let owners = self.owners(tokens);
        for (at, token) in tokens.0.iter().enumerate() {
            let continues = at > 1 && tokens.separated(at - 2);
            let owner = match continues {
                true => None,
                false => owners.get(token.text()),
            };
            if let Some(tree) = owner.and_then(|owner| self.tree(owner)) {
                tokens.follow(tree, at + 1);
            }
        }
    }

    fn owners(&self, tokens: &Tokens) -> BTreeMap<String, String> {
        let known = LANGUAGE.into_iter();
        let known = known.chain(self.others.keys().map(String::as_str));
        let known = BTreeSet::from_iter(known);
        let renamed = tokens.0.windows(3).filter_map(|three| match three {
            [owner, by, name] if by.kind() == SyntaxKind::AS_KW => {
                Some((name.text().to_owned(), owner.text().to_owned()))
            }
            _ => None,
        });
        let renamed = renamed.filter(|(_, owner)| known.contains(owner.as_str()));
        let own = known.iter().map(|name| (*name).to_owned());
        own.map(|name| (name.clone(), name))
            .chain(renamed)
            .collect()
    }
}

fn is_language(name: &str) -> bool {
    LANGUAGE.contains(&name)
}

pub fn shown_owner(name: &str) -> &str {
    let language = is_language(name);
    if language { STANDARD } else { name }
}

pub fn linked_owner(name: &str) -> &str {
    let language = is_language(name);
    if language { ALWAYS_LINKED } else { name }
}

struct Tokens(Vec<SyntaxToken>);

impl Tokens {
    fn of(text: &str) -> Self {
        let file = SourceFile::parse(text, EDITION).tree();
        let tokens = file.syntax().descendants_with_tokens();
        let tokens = tokens.filter_map(NodeOrToken::into_token);
        Self(tokens.filter(|token| !token.kind().is_trivia()).collect())
    }

    fn mention(&self, name: &str) -> bool {
        self.0.iter().enumerate().any(|(at, token)| {
            let before = at.checked_sub(1).and_then(|before| self.kind(before));
            let declared = before.is_some_and(|before| DECLARING.contains(&before));
            token.text() == name && !declared
        })
    }

    fn kind(&self, at: usize) -> Option<SyntaxKind> {
        self.0.get(at).map(SyntaxToken::kind)
    }

    fn separated(&self, at: usize) -> bool {
        let named = self.kind(at) == Some(SyntaxKind::IDENT);
        named && self.after_colons(at + 1) == Some(at + 2)
    }

    fn after_colons(&self, at: usize) -> Option<usize> {
        match (self.kind(at), self.kind(at + 1)) {
            (Some(SyntaxKind::COLON2), _) => Some(at + 1),
            (Some(SyntaxKind::COLON), Some(SyntaxKind::COLON)) => Some(at + 2),
            _ => None,
        }
    }

    fn follow(&self, tree: &mut NameTree, at: usize) -> usize {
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
        match self.0.get(at) {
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
