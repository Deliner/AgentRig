use crate::structural_lint::architecture::rust_semantics::{
    crate_database::CrateCopy,
    name_asking::{Asker, Records, Sources},
    opened_names::openings,
    syntax_reading::{applied_attributes, is_built},
};
use base_db::{EditionedFileId, all_crates};
use cfg::CfgOptions;
use hir::{HirFileId, InFile};
use hir_def::nameres::{ModuleOrigin, crate_def_map};
use ide_db::RootDatabase;
use std::collections::HashSet;
use syntax::{
    AstNode, SyntaxNode,
    ast::{self, HasAttrs},
    match_ast,
};

pub(super) struct Walk<'d, 'a> {
    pub db: &'d RootDatabase,
    pub cfg: &'d CfgOptions,
    pub asker: Asker<'d, 'a>,
    pub expansions: usize,
    pub derives: usize,
}

pub fn walk<'a>(copy: &CrateCopy<'a>, sources: &Sources<'_, 'a>) -> Records<'a> {
    let db = sources.database;
    let mut walk = Walk {
        db,
        cfg: &copy.cfg,
        asker: Asker::new(sources),
        expansions: 0,
        derives: 0,
    };
    let crates = all_crates(db);
    let mut crates = crates.iter();
    let own = crates.find(|krate| krate.root_file_id(db).file_id(db) == copy.root);
    if let Some(own) = own {
        let mut files = HashSet::new();
        for (module, data) in crate_def_map(db, *own).modules() {
            let file = match data.origin {
                ModuleOrigin::CrateRoot { definition } => definition,
                ModuleOrigin::File { definition, .. } => {
                    walk.declared(module, definition);
                    definition
                }
                ModuleOrigin::Inline { .. } | ModuleOrigin::BlockExpr { .. } => continue,
            };
            let fresh = files.insert(file);
            if fresh {
                walk.file(file);
            }
        }
        walk.undeclared(*own);
        openings(db, *own, &mut walk.asker);
    }
    walk.asker.into_records()
}

impl Walk<'_, '_> {
    fn file(&mut self, file: EditionedFileId) {
        let read = self.asker.file(file);
        self.asker.records().meaning.read.extend(read);
        let tree = self.asker.semantics().parse(file);
        self.visit(file.into(), tree.syntax());
    }

    pub fn inside(&mut self, file: HirFileId, node: &SyntaxNode) {
        for child in node.children() {
            self.visit(file, &child);
        }
    }

    pub fn visit(&mut self, file: HirFileId, node: &SyntaxNode) {
        let Some(owner) = ast::AnyHasAttrs::cast(node.clone()) else {
            return self.go_into(file, node);
        };
        let metas = applied_attributes(self.cfg, owner.attrs());
        let left_out = !is_built(self.cfg, &metas);
        if left_out {
            return;
        }
        let derives = self.derives;
        self.attributes(InFile::new(file, node), &metas);
        self.go_into(file, node);
        self.derives = derives;
    }

    fn go_into(&mut self, file: HirFileId, node: &SyntaxNode) {
        match_ast! {
            match node {
                ast::Attr(_) => {},
                ast::Visibility(_) => {},
                ast::MacroCall(call) => self.called(file, &call),
                ast::MacroRules(rules) => self.rules(file, &rules),
                ast::Use(line) => self.use_line(file, &line),
                ast::ExternCrate(line) => self.named_crate(file, &line),
                ast::Path(path) => self.path(file, &path),
                ast::IdentPat(pattern) => {
                    self.pattern(file, &pattern);
                    self.inside(file, node);
                },
                _ => self.inside(file, node),
            }
        }
    }
}
