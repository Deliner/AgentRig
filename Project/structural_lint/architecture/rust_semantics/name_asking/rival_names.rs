use super::{asked_names::Written, asker::Asker, hearing::Hearing, records::Rival};
use crate::structural_lint::architecture::rust_semantics::{
    meaning::EDITION, name_resolution::ImportLine,
};
use hir::{HasSource, HirFileId, InFile, ModuleDef};
use hir_def::per_ns::Namespace;
use hir_expand::name::Name;
use ide_db::RootDatabase;
use std::collections::HashMap;
use syntax::{AstNode, SourceFile, SyntaxNode, ast};

impl Asker<'_, '_> {
    pub fn learn_rivals(&mut self, written: &Written<'_>, name: &Name, hearing: &Hearing) {
        let comes_from_outside = hearing.names_another_crate();
        let resolver = comes_from_outside.then(|| self.resolver(written));
        let Some(resolver) = resolver.flatten() else {
            return;
        };
        let db = self.semantics().db;
        let declared = self.declared(resolver.module());
        let Some(named) = declared.get(name) else {
            return;
        };
        for item in named.iter().filter_map(|item| source(db, *item)) {
            self.yield_to(&item, hearing);
        }
    }

    pub fn learn_rivals_in_a_text(
        &mut self,
        file: HirFileId,
        group: &SyntaxNode,
        lines: &[ImportLine],
    ) {
        let items = match lines {
            [] => HashMap::new(),
            [_, ..] => items_of(group),
        };
        for line in lines {
            let Some(name) = line.own_name() else {
                continue;
            };
            let written = Written {
                file,
                node: group,
                range: line.place().range,
                path: line.path().clone(),
                spaces: &[Namespace::Types, Namespace::Values],
                line: Some(line.place()),
            };
            for item in items.get(name.as_str()).into_iter().flatten() {
                let hearing = self.hear(&written);
                self.yield_to(item, &hearing);
            }
        }
    }

    fn yield_to(&mut self, item: &SyntaxNode, hearing: &Hearing) {
        let spaces = ast::Item::cast(item.clone()).map_or(&[][..], |item| spaces(&item));
        for space in spaces {
            let paths = hearing.other_crates_names(*space);
            let rivals = paths.map(|path| Rival {
                path: path.clone(),
                space: *space,
            });
            self.records().rivals.extend(rivals);
        }
    }
}

fn items_of(group: &SyntaxNode) -> HashMap<String, Vec<SyntaxNode>> {
    let text = group.text().to_string();
    let inside = text.get(1..text.len().saturating_sub(1));
    let read = SourceFile::parse(inside.unwrap_or_default(), EDITION);
    let mut items: HashMap<String, Vec<SyntaxNode>> = HashMap::new();
    for item in read.tree().syntax().children() {
        for name in item.children().filter_map(ast::Name::cast) {
            let named = items.entry(name.text().to_string());
            named.or_default().push(item.clone());
        }
    }
    items
}

fn source(db: &RootDatabase, item: ModuleDef) -> Option<SyntaxNode> {
    match item {
        ModuleDef::Module(item) => written(item.declaration_source(db)),
        ModuleDef::Function(item) => written(item.source(db)),
        ModuleDef::Adt(item) => written(item.source(db)),
        ModuleDef::Const(item) => written(item.source(db)),
        ModuleDef::Static(item) => written(item.source(db)),
        ModuleDef::Trait(item) => written(item.source(db)),
        ModuleDef::TypeAlias(item) => written(item.source(db)),
        ModuleDef::EnumVariant(_) | ModuleDef::BuiltinType(_) | ModuleDef::Macro(_) => None,
    }
}

fn written(item: Option<InFile<impl AstNode>>) -> Option<SyntaxNode> {
    item.map(|item| item.value.syntax().clone())
}

fn spaces(item: &ast::Item) -> &'static [Namespace] {
    match item {
        ast::Item::Struct(item) => match item.field_list() {
            Some(ast::FieldList::RecordFieldList(_)) => &[Namespace::Types],
            Some(ast::FieldList::TupleFieldList(_)) | None => {
                &[Namespace::Types, Namespace::Values]
            }
        },
        ast::Item::Enum(_)
        | ast::Item::Module(_)
        | ast::Item::Trait(_)
        | ast::Item::TypeAlias(_)
        | ast::Item::Union(_) => &[Namespace::Types],
        ast::Item::Const(_) | ast::Item::Fn(_) | ast::Item::Static(_) => &[Namespace::Values],
        ast::Item::AsmExpr(_)
        | ast::Item::ExternBlock(_)
        | ast::Item::ExternCrate(_)
        | ast::Item::Impl(_)
        | ast::Item::MacroCall(_)
        | ast::Item::MacroDef(_)
        | ast::Item::MacroRules(_)
        | ast::Item::Use(_) => &[],
    }
}
