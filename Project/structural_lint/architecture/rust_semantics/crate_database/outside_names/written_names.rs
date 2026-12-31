use super::{
    local_names::local_names,
    name_tree::NameTree,
    stand_in::{other, standard},
    written_tokens::{Begins, Tokens, word},
};
use crate::structural_lint::architecture::rust_semantics::meaning::Project;
use base_db::CrateName;
use hir_def::per_ns::Namespace;
use std::collections::{BTreeMap, BTreeSet};
use syntax::SyntaxKind;

const LANGUAGE: [&str; 3] = ["core", "alloc", "std"];
pub const STANDARD: &str = "std";

pub struct WrittenNames {
    standard: NameTree,
    others: BTreeMap<String, NameTree>,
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
            own_modules: BTreeSet::new(),
        };
        let texts = Vec::from_iter(project.texts.values().map(|text| Tokens::of(text)));
        for tokens in &texts {
            written.own_modules.extend(tokens.modules());
        }
        for tokens in &texts {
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

    pub fn yield_to_a_rival(&mut self, path: &[String], space: Namespace) -> bool {
        let Some((owner, rest)) = path.split_first() else {
            return false;
        };
        let tree = self.tree(owner);
        tree.is_some_and(|tree| tree.yield_to_a_rival(rest, space))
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
        let local = local_names(&tokens.file);
        all.filter(|(name, _)| !local.contains(name)).collect()
    }
}

pub fn is_language(name: &str) -> bool {
    LANGUAGE.contains(&name)
}
