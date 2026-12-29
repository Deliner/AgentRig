use super::{import_line::ImportLine, outside_path::is_outside, question::Question};
use hir_def::{
    ModuleDefId, ModuleId,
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

pub(super) struct SeenName {
    pub definition: ModuleDefId,
    pub line: Option<ImportLine>,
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

    pub fn left(&self) -> Option<usize> {
        self.left.or(Some(self.wanted.rest.len()))
    }

    pub fn seen(&self, db: &RootDatabase) -> Option<SeenName> {
        let Wanted { name, space, .. } = self.wanted;
        match self.module {
            Some(module) => {
                let path = ModPath::from_segments(PathKind::SELF, [name.clone()]);
                named(db, &module.resolver(db), &path, space)
            }
            None => {
                let path = ModPath::from_segments(self.question.path.kind, [name.clone()]);
                named(db, self.question.resolver, &path, space)
            }
        }
    }
}

pub(super) fn named(
    db: &RootDatabase,
    resolver: &Resolver<'_>,
    path: &ModPath,
    space: Namespace,
) -> Option<SeenName> {
    let named = resolver.resolve_module_path_in_items(db, path);
    let item = match space {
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
    }?;
    let line = item.import.and_then(|import| ImportLine::of(db, import));
    Some(SeenName {
        definition: item.def,
        line: line.filter(|line| !is_outside(db, line.module().krate(db))),
        visibility: item.vis,
    })
}
