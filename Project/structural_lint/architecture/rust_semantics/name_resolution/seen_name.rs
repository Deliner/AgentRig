use super::{
    answer::{Answer, Found, Sure},
    import_line::{ImportLine, LinePlace},
    module_lines::ModuleLines,
    outside_path::is_outside,
    question::Question,
    unseen_names::{needs_a_prelude, prelude_lacks},
};
use hir::{Enum, HasVisibility as _};
use hir_def::{
    AdtId, HasModule, ModuleDefId, ModuleId,
    expr_store::HygieneId,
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
use std::{collections::HashSet, rc::Rc};

pub(super) struct SeenName {
    pub definition: ModuleDefId,
    pub line: Option<Rc<ImportLine>>,
    pub visibility: Visibility,
}

impl SeenName {
    pub fn is_by_a_wildcard(&self) -> bool {
        let line = self.line.as_ref();
        line.is_some_and(|line| line.is_wildcard())
    }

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

impl Wanted<'_> {
    pub fn path(&self, kind: PathKind) -> ModPath {
        let names = [self.name].into_iter().chain(self.rest);
        ModPath::from_segments(kind, names.cloned())
    }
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

    pub fn surely_names_a_crate(&self) -> bool {
        let begins_with_colons = match self.question.path.kind {
            PathKind::Abs => true,
            PathKind::Plain | PathKind::Super(_) | PathKind::Crate | PathKind::DollarCrate(_) => {
                false
            }
        };
        begins_with_colons && self.module.is_none()
    }

    pub fn left(&self) -> Option<usize> {
        self.left.or(Some(self.wanted.rest.len()))
    }

    pub fn made_here(&self) -> Answer {
        let found = self.module.map_or(Found::InPlace, Found::From);
        Answer {
            left: self.left(),
            ..Answer::of(found, Sure::Supposed)
        }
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
        let by_a_crate = item.import.is_some_and(|import| match import {
            ImportOrExternCrate::ExternCrate(_) => true,
            ImportOrExternCrate::Glob(_) | ImportOrExternCrate::Import(_) => false,
        });
        let line = item.import.and_then(|import| lines.bringing(db, import));
        let line = line.filter(|line| !is_outside(db, line.module().krate(db)));
        let is_unnamed = line.is_none() && !by_a_crate;
        let by_the_prelude = is_unnamed && self.names_a_prelude(db, item.def);
        let is_absent = by_the_prelude
            && needs_a_prelude(db, item.def)
            && prelude_lacks(db, lines, self.start(), self.wanted.name);
        if is_absent {
            return None;
        }
        Some(SeenName {
            definition: item.def,
            line,
            visibility: item.vis,
        })
    }

    pub fn names_a_prelude(&self, db: &RootDatabase, definition: ModuleDefId) -> bool {
        let own = self.question.resolver.krate();
        let declaring = definition.module(db);
        let elsewhere = declaring.is_some_and(|module| module.krate(db) != own);
        elsewhere && self.module.is_none()
    }

    pub fn asks_a_closed_variant(&self, db: &RootDatabase, definition: ModuleDefId) -> bool {
        let ModuleDefId::AdtId(AdtId::EnumId(around)) = definition else {
            return false;
        };
        let variant = self.wanted.rest.len().checked_sub(1);
        let asking = variant.map(|variant| self.question.asking(variant));
        asking.is_some_and(|asking| {
            !Enum::from(around)
                .visibility(db)
                .is_visible_from(db, asking)
        })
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

pub fn line_by_a_crate(
    db: &RootDatabase,
    line: Rc<ImportLine>,
    lines: &mut ModuleLines,
) -> Option<LinePlace> {
    let mut read = HashSet::new();
    let mut next = Some(line);
    while let Some(line) = next.take() {
        let place = line.place();
        let leaves_the_bodies = place.file.macro_file().is_none() || !read.insert(place);
        if leaves_the_bodies {
            return None;
        }
        let question = Question {
            resolver: &line.module().resolver(db),
            path: line.path().clone(),
            space: Namespace::Types,
            hygiene: HygieneId::ROOT,
            line: Some(place),
            last_writers: &[],
        };
        match first_name(db, &question, lines) {
            FirstName::OfACrate => return Some(place),
            FirstName::ByALine(earlier) => next = Some(earlier),
            FirstName::Local | FirstName::InScope | FirstName::Unseen => {}
        }
    }
    None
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
