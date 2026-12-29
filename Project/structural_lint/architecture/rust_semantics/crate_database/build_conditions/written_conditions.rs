use super::condition_texts::predicates;
use crate::structural_lint::architecture::rust_semantics::{
    meaning::{EDITION, Project, folder, normal},
    syntax_reading::condition_of,
};
use cfg::CfgExpr;
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    slice::from_ref,
};
use syntax::{
    AstNode, SourceFile, SyntaxNode,
    ast::{self, HasAttrs, HasName},
};

#[derive(Default)]
pub(super) struct Conditions {
    pub present: Vec<CfgExpr>,
    pub absent: Vec<CfgExpr>,
}

impl Conditions {
    pub fn of(project: Project<'_>) -> Self {
        let mut reading = Reading {
            texts: project.texts,
            seen: HashSet::new(),
            found: Self::default(),
        };
        for file in project.roots {
            let modules = folder(file);
            reading.file(Source { file, modules }, &Given::default());
        }
        reading.found
    }
}

#[derive(Clone, Default, PartialEq, Eq, Hash)]
struct Given(Vec<CfgExpr>);

impl Given {
    fn with(&self, own: &[CfgExpr]) -> Self {
        Self([self.0.as_slice(), own].concat())
    }

    fn whole(&self) -> CfgExpr {
        CfgExpr::All(self.0.iter().cloned().collect())
    }
}

struct Reading<'a> {
    texts: &'a BTreeMap<PathBuf, String>,
    seen: HashSet<Seen>,
    found: Conditions,
}

#[derive(PartialEq, Eq, Hash)]
struct Seen {
    file: PathBuf,
    given: Given,
}

#[derive(Clone, Copy)]
struct Source<'p> {
    file: &'p Path,
    modules: &'p Path,
}

struct Homes<'p> {
    paths: &'p Path,
    modules: &'p Path,
}

impl Reading<'_> {
    fn file(&mut self, source: Source<'_>, given: &Given) {
        let Source { file, modules } = source;
        let Some(text) = self.texts.get(file) else {
            return;
        };
        let fresh = self.seen.insert(Seen {
            file: file.to_owned(),
            given: given.clone(),
        });
        if fresh {
            let tree = SourceFile::parse(text, EDITION).tree();
            let given = self.owned(tree.attrs(), given);
            let paths = folder(file);
            self.inside(&Homes { paths, modules }, tree.syntax(), &given);
        }
    }

    fn inside(&mut self, homes: &Homes<'_>, node: &SyntaxNode, given: &Given) {
        for child in node.children() {
            let owner = ast::AnyHasAttrs::cast(child.clone());
            let owned = owner.map(|owner| self.owned(owner.attrs(), given));
            let here = owned.as_ref().unwrap_or(given);
            let module = ast::Module::cast(child.clone());
            let tokens = ast::TokenTree::can_cast(child.kind());
            match (module, tokens) {
                (Some(module), _) => self.module(homes, &module, here),
                (None, true) => {
                    for own in predicates(&child) {
                        self.note(here, &[own]);
                    }
                }
                (None, false) => self.inside(homes, &child, here),
            }
        }
    }

    fn module(&mut self, homes: &Homes<'_>, module: &ast::Module, given: &Given) {
        let Some(name) = module.name() else {
            return;
        };
        let inner = homes.modules.join(name.text().trim_prefix("r#"));
        if let Some(items) = module.item_list() {
            let homes = Homes {
                paths: &inner,
                modules: &inner,
            };
            let given = self.owned(items.attrs(), given);
            self.inside(&homes, items.syntax(), &given);
            return;
        }
        for moved in moved(module) {
            let file = &normal(&homes.paths.join(moved));
            let modules = folder(file);
            self.file(Source { file, modules }, given);
        }
        for file in [inner.with_extension("rs"), inner.join("mod.rs")] {
            let source = Source {
                file: &file,
                modules: &inner,
            };
            self.file(source, given);
        }
    }

    fn owned(&mut self, attributes: impl Iterator<Item = ast::Attr>, given: &Given) -> Given {
        let mut own = Vec::new();
        for meta in attributes.filter_map(|attribute| attribute.meta()) {
            match meta {
                ast::Meta::CfgAttrMeta(meta) => own.extend(self.applied(&meta, given)),
                meta @ (ast::Meta::CfgMeta(_)
                | ast::Meta::KeyValueMeta(_)
                | ast::Meta::PathMeta(_)
                | ast::Meta::TokenTreeMeta(_)
                | ast::Meta::UnsafeMeta(_)) => own.extend(condition_of(&meta)),
            }
        }
        own.retain(|one| !given.0.contains(one));
        self.note(given, &own);
        given.with(&own)
    }

    fn applied(&mut self, meta: &ast::CfgAttrMeta, given: &Given) -> Vec<CfgExpr> {
        let Some(condition) = meta.cfg_predicate().map(CfgExpr::parse_from_ast) else {
            return Vec::new();
        };
        self.note(given, from_ref(&condition));
        let given = given.with(from_ref(&condition));
        let mut wanted = Vec::new();
        for inner in meta.metas() {
            match inner {
                ast::Meta::CfgAttrMeta(meta) => wanted.extend(self.applied(&meta, &given)),
                meta @ (ast::Meta::CfgMeta(_)
                | ast::Meta::KeyValueMeta(_)
                | ast::Meta::PathMeta(_)
                | ast::Meta::TokenTreeMeta(_)
                | ast::Meta::UnsafeMeta(_)) => wanted.extend(condition_of(&meta)),
            }
        }
        let without = CfgExpr::Not(Box::new(condition));
        let wanted = wanted.into_iter();
        let wanted = wanted.map(|wanted| CfgExpr::Any(Box::new([without.clone(), wanted])));
        wanted.collect()
    }

    fn note(&mut self, given: &Given, own: &[CfgExpr]) {
        let conditional = !own.is_empty();
        if conditional {
            self.found.present.push(given.with(own).whole());
            let missing = CfgExpr::Not(Box::new(Given(own.to_vec()).whole()));
            self.found.absent.push(given.with(&[missing]).whole());
        }
    }
}

fn moved(module: &ast::Module) -> Vec<String> {
    let nodes = module
        .attrs()
        .flat_map(|attribute| attribute.syntax().descendants());
    let values = nodes.filter_map(ast::KeyValueMeta::cast);
    let paths = values.filter(|value| {
        let name = value.path().map(|path| path.syntax().text().to_string());
        name.as_deref() == Some("path")
    });
    paths.filter_map(|path| literal(path.expr()?)).collect()
}

fn literal(value: ast::Expr) -> Option<String> {
    let ast::Expr::Literal(value) = value else {
        return None;
    };
    let ast::LiteralKind::String(text) = value.kind() else {
        return None;
    };
    text.value().ok().map(|text| text.into_owned())
}
