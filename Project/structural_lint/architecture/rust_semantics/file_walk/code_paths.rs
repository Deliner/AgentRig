use super::walk::Walk;
use crate::structural_lint::architecture::rust_semantics::{
    name_asking::{WhenMissing, Written},
    name_resolution::written_context,
};
use hir::HirFileId;
use hir_def::{ModuleDefId, per_ns::Namespace};
use hir_expand::{
    mod_path::{ModPath, PathKind},
    name::AsName,
};
use std::iter::successors;
use syntax::{
    AstNode, SyntaxKind,
    ast::{self, HasName, PathSegmentKind},
};

impl Walk<'_, '_> {
    pub fn path(&mut self, file: HirFileId, path: &ast::Path) {
        let node = path.syntax();
        let space = match node.parent().map(|parent| parent.kind()) {
            Some(SyntaxKind::PATH_EXPR | SyntaxKind::PATH_PAT | SyntaxKind::TUPLE_STRUCT_PAT) => {
                Namespace::Values
            }
            _ => Namespace::Types,
        };
        if let Some(whole) = self.whole(file, path) {
            let missing = reported(&whole);
            let first = successors(Some(path.clone()), start).last();
            let written = Written {
                file,
                node,
                range: first.as_ref().unwrap_or(path).syntax().text_range(),
                path: whole,
                spaces: &[space],
                line: None,
            };
            self.asker.tell(&written, missing);
        }
        self.arguments(file, path);
    }

    fn arguments(&mut self, file: HirFileId, path: &ast::Path) {
        for segment in path.segments() {
            let parts = segment.syntax().children();
            for part in parts.filter(|part| part.kind() != SyntaxKind::NAME_REF) {
                match ast::TypeAnchor::cast(part.clone()) {
                    Some(anchor) => self.anchor(file, &anchor, start(path).as_ref()),
                    None => self.visit(file, &part),
                }
            }
        }
    }

    fn anchor(&mut self, file: HirFileId, anchor: &ast::TypeAnchor, start: Option<&ast::Path>) {
        for part in anchor.syntax().children() {
            let named = ast::PathType::cast(part.clone()).and_then(|part| part.path());
            match named.filter(|named| Some(named) == start) {
                Some(asked) => self.arguments(file, &asked),
                None => self.visit(file, &part),
            }
        }
    }

    pub fn whole(&self, file: HirFileId, path: &ast::Path) -> Option<ModPath> {
        let whole = match start(path) {
            Some(start) => {
                let start = self.whole(file, &start)?;
                let rest = path.segments().filter_map(|segment| segment.name_ref());
                let rest = rest.map(|name| name.as_name());
                let names = start.segments().iter().cloned().chain(rest);
                ModPath::from_segments(start.kind, names)
            }
            None => {
                let context = &mut |range| written_context(self.db, file, range);
                ModPath::from_src(self.db, path.clone(), context)?
            }
        };
        let itself = whole.segments().is_empty();
        (!itself).then_some(whole)
    }

    pub fn pattern(&mut self, file: HirFileId, pattern: &ast::IdentPat) {
        let node = pattern.syntax();
        let binds = pattern.at_token().is_some() || pattern.ref_token().is_some();
        let (Some(name), false) = (pattern.name(), binds) else {
            return;
        };
        let written = Written {
            file,
            node,
            range: node.text_range(),
            path: ModPath::from_segments(PathKind::Plain, [name.as_name()]),
            spaces: &[Namespace::Values],
            line: None,
        };
        let resolver = self.asker.resolver(&written);
        let named =
            resolver.map(|resolver| resolver.resolve_module_path_in_items(self.db, &written.path));
        let value = named.and_then(|named| named.values).map(|item| item.def);
        let constant = value.is_some_and(|value| match value {
            ModuleDefId::ConstId(_)
            | ModuleDefId::StaticId(_)
            | ModuleDefId::EnumVariantId(_)
            | ModuleDefId::AdtId(_) => true,
            ModuleDefId::ModuleId(_)
            | ModuleDefId::FunctionId(_)
            | ModuleDefId::TraitId(_)
            | ModuleDefId::TypeAliasId(_)
            | ModuleDefId::BuiltinType(_)
            | ModuleDefId::MacroId(_) => false,
        });
        if constant {
            self.asker.tell(&written, WhenMissing::StaySilent);
        }
    }
}

fn start(path: &ast::Path) -> Option<ast::Path> {
    let PathSegmentKind::Type {
        type_ref,
        trait_ref,
    } = path.segments().next()?.kind()?
    else {
        return None;
    };
    let named = trait_ref
        .or_else(|| type_ref.and_then(|named| ast::PathType::cast(named.syntax().clone())));
    named?.path()
}

pub(super) fn reported(path: &ModPath) -> WhenMissing {
    match (path.kind, path.segments().len()) {
        (PathKind::Plain | PathKind::Abs, 1) => WhenMissing::StaySilent,
        _ => WhenMissing::Report,
    }
}
