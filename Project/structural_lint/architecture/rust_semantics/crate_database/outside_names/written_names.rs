use super::{
    local_names::local_names,
    name_tree::NameTree,
    rival_items::{Rival, rival_items},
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
pub const STANDARD: &str = "std";
const NAMING: [SyntaxKind; 4] = [
    SyntaxKind::IDENT,
    SyntaxKind::CRATE_KW,
    SyntaxKind::SELF_KW,
    SyntaxKind::SUPER_KW,
];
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
    own_modules: BTreeSet<String>,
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
            own_modules: BTreeSet::new(),
        };
        let texts = project.texts.iter();
        let texts = Vec::from_iter(texts.map(|(file, text)| (file, Tokens::of(text))));
        for (_, tokens) in &texts {
            written.own_modules.extend(tokens.modules());
        }
        for (file, tokens) in &texts {
            let named = project.crates.keys().filter(|name| tokens.mention(name));
            let named = BTreeSet::from_iter(named.cloned());
            written.own_crates.insert((*file).clone(), named);
            written.read(tokens);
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
        for (at, token) in tokens.all.iter().enumerate() {
            let owner = match tokens.begins(at) {
                Begins::Nothing => None,
                Begins::AGlobalPath => Some(word(token)),
                Begins::APath => owners.get(word(token)).map(String::as_str),
            };
            if let Some(tree) = owner.and_then(|owner| self.tree(owner)) {
                tokens.follow(tree, at + 1);
            }
        }
        for Rival { path, spaces } in &tokens.rivals {
            let owner = path.first().and_then(|first| owners.get(first));
            if let Some(tree) = owner.and_then(|owner| self.tree(owner)) {
                tree.yield_to_a_rival(&path[1..], spaces);
            }
        }
    }

    fn owners(&self, tokens: &Tokens) -> BTreeMap<String, String> {
        let known = LANGUAGE.into_iter();
        let known = known.chain(self.others.keys().map(String::as_str));
        let known = BTreeSet::from_iter(known);
        let renamed = tokens.all.windows(3).filter_map(|three| match three {
            [owner, by, name] if by.kind() == SyntaxKind::AS_KW => {
                Some((name.text().to_owned(), owner.text().to_owned()))
            }
            _ => None,
        });
        let renamed = renamed.filter(|(_, owner)| known.contains(owner.as_str()));
        let own = known.iter().map(|name| (*name).to_owned());
        let all = own.map(|name| (name.clone(), name)).chain(renamed);
        let may_be_own = tokens.may_take_unseen_names();
        let own = may_be_own.then_some(&self.own_modules);
        let all = all.filter(|(name, _)| own.is_none_or(|own| !own.contains(name)));
        all.filter(|(name, _)| !tokens.local.contains(name))
            .collect()
    }
}

pub fn is_language(name: &str) -> bool {
    LANGUAGE.contains(&name)
}

fn is_in_a_text(token: &SyntaxToken) -> bool {
    let around = token.parent();
    around.is_some_and(|around| around.kind() == SyntaxKind::TOKEN_TREE)
}

fn word(token: &SyntaxToken) -> &str {
    token.text().trim_prefix("r#")
}

fn is_in_a_string(token: &SyntaxToken, name: &str) -> bool {
    let may_name = token.kind() == SyntaxKind::STRING && is_in_a_text(token);
    let mut words = token
        .text()
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_');
    may_name && words.any(|word| word == name)
}

enum Begins {
    Nothing,
    APath,
    AGlobalPath,
}

struct Tokens {
    all: Vec<SyntaxToken>,
    local: BTreeSet<String>,
    rivals: Vec<Rival>,
}

impl Tokens {
    fn of(text: &str) -> Self {
        let file = SourceFile::parse(text, EDITION).tree();
        let tokens = file.syntax().descendants_with_tokens();
        let tokens = tokens.filter_map(NodeOrToken::into_token);
        Self {
            all: tokens.filter(|token| !token.kind().is_trivia()).collect(),
            local: local_names(&file),
            rivals: rival_items(&file),
        }
    }

    fn modules(&self) -> impl Iterator<Item = String> {
        let pairs = self.all.windows(2).filter_map(|pair| match pair {
            [declares, name] if declares.kind() == SyntaxKind::MOD_KW => Some(name),
            _ => None,
        });
        pairs.map(|name| name.text().to_owned())
    }

    fn may_take_unseen_names(&self) -> bool {
        let mut pairs = self.all.windows(2);
        pairs.any(|pair| match (pair[0].kind(), pair[1].kind()) {
            (SyntaxKind::COLON2, SyntaxKind::STAR) => true,
            (SyntaxKind::USE_KW, _) => is_in_a_text(&pair[0]),
            _ => false,
        })
    }

    fn mention(&self, name: &str) -> bool {
        self.all.iter().enumerate().any(|(at, token)| {
            let before = at.checked_sub(1).and_then(|before| self.kind(before));
            let declared = before.is_some_and(|before| DECLARING.contains(&before));
            let named = word(token) == name || is_in_a_string(token, name);
            named && !declared
        })
    }

    fn kind(&self, at: usize) -> Option<SyntaxKind> {
        self.all.get(at).map(SyntaxToken::kind)
    }

    fn begins(&self, at: usize) -> Begins {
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
