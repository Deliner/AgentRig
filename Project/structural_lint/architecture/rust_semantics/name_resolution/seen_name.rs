use super::{
    import_line::ImportLine, module_lines::ModuleLines, outside_path::is_outside,
    question::Question,
};
use hir_def::{
    HasModule, ModuleDefId, ModuleId,
    item_scope::ImportOrExternCrate,
    per_ns::{Item, Namespace},
    resolver::{HasResolver, Resolver},
    visibility::Visibility,
};
use hir_expand::{
    mod_path::{ModPath, PathKind},
    name::Name,
};
use ide_db::RootDatabase;
use std::rc::Rc;

pub(super) struct SeenName {
    pub definition: ModuleDefId,
    pub line: Option<Rc<ImportLine>>,
    pub visibility: Visibility,
}

impl SeenName {
    pub fn is_open_to(&self, db: &RootDatabase, asking: ModuleId) -> bool {
        let taken = self.line.as_ref().filter(|line| line.takes_the_item());
        let as_declared = taken.is_some_and(|line| line.is_open_to(db, asking));
        as_declared || self.visibility.is_visible_from(db, asking)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Wanted<'n> {
    pub name: &'n Name,
    pub rest: &'n [Name],
    pub space: Namespace,
}

#[derive(Clone, Copy)]
pub(super) struct Stand<'s, 'd> {
    pub question: &'s Question<'s, 'd>,
    pub module: Option<ModuleId>,
    pub wanted: Wanted<'s>,
    pub left: Option<usize>,
}

impl Stand<'_, '_> {
    pub fn asking(&self) -> ModuleId {
        self.question.asking(self.wanted.rest.len())
    }

    pub fn start(&self) -> ModuleId {
        self.module.unwrap_or(self.question.resolver.module())
    }

    pub fn is_of_the_line(&self, line: &ImportLine) -> bool {
        let Question {
            line: asked,
            last_writers,
            ..
        } = self.question;
        let in_its_path = self.wanted.rest.len() >= last_writers.len();
        in_its_path && *asked == Some(line.place())
    }

    pub fn left(&self) -> Option<usize> {
        self.left.or(Some(self.wanted.rest.len()))
    }

    pub fn seen(&self, db: &RootDatabase, lines: &mut ModuleLines) -> Option<SeenName> {
        let Wanted { name, space, .. } = self.wanted;
        let item = match self.module {
            Some(module) => {
                let path = ModPath::from_segments(PathKind::SELF, [name.clone()]);
                named(db, &module.resolver(db), &path, space)
            }
            None => {
                let path = ModPath::from_segments(self.question.path.kind, [name.clone()]);
                named(db, self.question.resolver, &path, space)
            }
        }?;
        let line = item.import.and_then(|import| lines.bringing(db, import));
        Some(SeenName {
            definition: item.def,
            line: line.filter(|line| !is_outside(db, line.module().krate(db))),
            visibility: item.vis,
        })
    }

    pub fn names_a_prelude(&self, db: &RootDatabase, definition: ModuleDefId) -> bool {
        let own = self.question.resolver.krate();
        let declaring = definition.module(db);
        let elsewhere = declaring.is_some_and(|module| module.krate(db) != own);
        elsewhere && self.module.is_none()
    }

    pub fn declares(&self, db: &RootDatabase, definition: ModuleDefId) -> bool {
        let own = self
            .module
            .filter(|module| !is_outside(db, module.krate(db)));
        own.is_some_and(|module| {
            let mut declared = module.def_map(db)[module].scope.declarations();
            declared.any(|item| item == definition)
        })
    }
}

pub(super) fn named(
    db: &RootDatabase,
    resolver: &Resolver<'_>,
    path: &ModPath,
    space: Namespace,
) -> Option<Item<ModuleDefId, ImportOrExternCrate>> {
    let named = resolver.resolve_module_path_in_items(db, path);
    match space {
        Namespace::Types => named.types,
        Namespace::Values => named.values.map(|item| Item {
            def: item.def,
            vis: item.vis,
            import: item.import.map(ImportOrExternCrate::from),
        }),
        Namespace::Macros => named.macros.map(|item| Item {
            def: ModuleDefId::MacroId(item.def),
            vis: item.vis,
            import: item.import,
        }),
    }
}

pub enum FirstName {
    Local,
    InScope,
    ByALine(Rc<ImportLine>),
    OfACrate,
    Unseen,
}

pub fn first_name(
    db: &RootDatabase,
    question: &Question<'_, '_>,
    lines: &mut ModuleLines,
) -> FirstName {
    let path = &question.path;
    match path.kind {
        PathKind::Super(_) => return FirstName::InScope,
        PathKind::Crate | PathKind::Abs | PathKind::DollarCrate(_) => return FirstName::OfACrate,
        PathKind::Plain if question.names_local(db) => return FirstName::Local,
        PathKind::Plain => {}
    }
    let space = match path.segments() {
        [_] => question.space,
        [] | [_, _, ..] => Namespace::Types,
    };
    let first = path.segments().iter().take(1).cloned();
    let first = ModPath::from_segments(PathKind::Plain, first);
    let Some(item) = named(db, question.resolver, &first, space) else {
        return FirstName::Unseen;
    };
    let line = item.import.and_then(|import| lines.bringing(db, import));
    if let Some(line) = line {
        return FirstName::ByALine(line);
    }
    let by_a_line = match item.import {
        Some(ImportOrExternCrate::Glob(_) | ImportOrExternCrate::Import(_)) => true,
        Some(ImportOrExternCrate::ExternCrate(_)) | None => false,
    };
    match by_a_line || is_of_a_module(db, item.def) {
        true => FirstName::InScope,
        false => FirstName::OfACrate,
    }
}

fn is_of_a_module(db: &RootDatabase, definition: ModuleDefId) -> bool {
    match definition {
        ModuleDefId::ModuleId(module) => module.containing_module(db).is_some(),
        ModuleDefId::MacroId(_) => false,
        ModuleDefId::FunctionId(_)
        | ModuleDefId::AdtId(_)
        | ModuleDefId::EnumVariantId(_)
        | ModuleDefId::ConstId(_)
        | ModuleDefId::StaticId(_)
        | ModuleDefId::TraitId(_)
        | ModuleDefId::TypeAliasId(_)
        | ModuleDefId::BuiltinType(_) => true,
    }
}
