use super::walk::Walk;
use crate::structural_lint::architecture::rust_semantics::{
    name_asking::{WhenMissing, Written},
    name_resolution::{is_one_word, written_context},
};
use hir::HirFileId;
use hir_def::{ModuleDefId, per_ns::Namespace};
use hir_expand::{
    mod_path::{ModPath, PathKind},
    name::AsName,
};
use syntax::{
    AstNode, SyntaxKind,
    ast::{self, HasName},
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
            let written = Written {
                file,
                node,
                range: node.text_range(),
                path: whole,
                spaces: &[space],
                line: None,
            };
            self.asker.tell(&written, missing);
        }
        for segment in path.segments() {
            let parts = segment.syntax().children();
            for part in parts.filter(|part| part.kind() != SyntaxKind::NAME_REF) {
                self.visit(file, &part);
            }
        }
    }

    pub fn whole(&self, file: HirFileId, path: &ast::Path) -> Option<ModPath> {
        let context = &mut |range| written_context(self.db, file, range);
        let whole = ModPath::from_src(self.db, path.clone(), context)?;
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

pub(super) fn reported(path: &ModPath) -> WhenMissing {
    match is_one_word(path) {
        true => WhenMissing::StaySilent,
        false => WhenMissing::Report,
    }
}
