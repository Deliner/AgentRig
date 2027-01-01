use super::walk::Walk;
use crate::structural_lint::architecture::rust_semantics::{
    name_asking::{WhenMissing, Written},
    name_resolution::{is_written_by_the_language, written_context},
};
use hir::HirFileId;
use hir_def::{ModuleDefId, per_ns::Namespace};
use hir_expand::{
    mod_path::{ModPath, PathKind},
    name::AsName,
};
use ide_db::RootDatabase;
use span::SyntaxContext;
use std::iter::successors;
use syntax::{
    AstNode, SyntaxKind, SyntaxNode, TextRange,
    ast::{self, HasName, PathSegmentKind},
};

impl Walk<'_, '_> {
    pub fn path(&mut self, file: HirFileId, path: &ast::Path) {
        let node = path.syntax();
        if let Some(whole) = self.whole(file, path) {
            let missing = reported(&whole);
            let first = successors(Some(path.clone()), start).last();
            let written = Written {
                file,
                node,
                range: first.as_ref().unwrap_or(path).syntax().text_range(),
                path: whole,
                spaces: &[space(path)],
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
                match ast::TypeAnchor::cast(part.clone()).and_then(|_| start(path)) {
                    Some(asked) => self.around(file, &part, &asked),
                    None => self.visit(file, &part),
                }
            }
        }
    }

    fn around(&mut self, file: HirFileId, node: &SyntaxNode, asked: &ast::Path) {
        for part in node.children() {
            let itself = part == *asked.syntax();
            let holds = asked.syntax().ancestors().any(|around| around == part);
            match (itself, holds) {
                (true, _) => self.arguments(file, asked),
                (false, true) => self.around(file, &part, asked),
                (false, false) => self.visit(file, &part),
            }
        }
    }

    pub fn whole(&self, file: HirFileId, path: &ast::Path) -> Option<ModPath> {
        let context = &mut |range| written_context(self.db, file, range);
        whole_path(self.db, path, context)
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

pub(super) fn whole_path(
    db: &RootDatabase,
    path: &ast::Path,
    context: &mut dyn FnMut(TextRange) -> SyntaxContext,
) -> Option<ModPath> {
    let whole = match start(path) {
        Some(start) => {
            let start = whole_path(db, &start, context)?;
            let rest = path.segments().filter_map(|segment| segment.name_ref());
            let rest = rest.map(|name| name.as_name());
            let names = start.segments().iter().cloned().chain(rest);
            ModPath::from_segments(start.kind, names)
        }
        None => ModPath::from_src(db, path.clone(), context)?,
    };
    let itself = whole.segments().is_empty();
    let written = !itself && !is_written_by_the_language(db, &whole);
    written.then_some(whole)
}

pub(super) fn space(path: &ast::Path) -> Namespace {
    match path.syntax().parent().map(|parent| parent.kind()) {
        Some(SyntaxKind::PATH_EXPR | SyntaxKind::PATH_PAT | SyntaxKind::TUPLE_STRUCT_PAT) => {
            Namespace::Values
        }
        _ => Namespace::Types,
    }
}

pub(super) fn start(path: &ast::Path) -> Option<ast::Path> {
    let PathSegmentKind::Type {
        type_ref,
        trait_ref,
    } = path.segments().next()?.kind()?
    else {
        return None;
    };
    let named = trait_ref.or_else(|| {
        let named = type_ref?.syntax().clone();
        let object = ast::DynTraitType::cast(named.clone());
        let bounds = object.and_then(|object| object.type_bound_list());
        let first = bounds.and_then(|bounds| bounds.bounds().next()?.ty());
        ast::PathType::cast(first.map_or(named, |first| first.syntax().clone()))
    });
    named?.path()
}

pub(super) fn reported(path: &ModPath) -> WhenMissing {
    match (path.kind, path.segments().len()) {
        (PathKind::Plain | PathKind::Abs, 1) => WhenMissing::StaySilent,
        _ => WhenMissing::Report,
    }
}
