use hir::{HasVisibility as _, ModuleDef};
use hir_def::{
    Lookup, ModuleDefId, ModuleId,
    item_scope::ImportOrExternCrate,
    per_ns::Namespace,
    resolver::HasResolver,
    src::use_tree_to_ast,
    visibility::{Visibility, visibility_from_ast},
};
use hir_expand::{
    HirFileId, InFile,
    mod_path::{ModPath, PathKind},
    name::{AsName, Name},
};
use ide_db::RootDatabase;
use span::SyntaxContext;
use syntax::{
    AstNode, TextRange,
    ast::{self, HasName, HasVisibility},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LinePlace {
    pub file: HirFileId,
    pub range: TextRange,
}

enum Brings {
    OneName(Name),
    ItsOwn(Name),
    Everything,
}

impl Brings {
    fn of(tree: &ast::UseTree, path: &ModPath) -> Option<Self> {
        let wildcard = tree.star_token().is_some();
        if wildcard {
            return Some(Self::Everything);
        }
        let name = match tree.rename() {
            Some(rename) => rename.name()?.as_name(),
            None => path.segments().last()?.clone(),
        };
        Some(match names_itself(tree) {
            true => Self::ItsOwn(name),
            false => Self::OneName(name),
        })
    }
}

#[derive(Clone, Copy)]
pub(super) enum Origin {
    Code,
    TextOfAMacro,
}

pub(super) struct Around<'n> {
    pub module: ModuleId,
    pub file: HirFileId,
    pub origin: Origin,
    pub written: &'n dyn Fn(TextRange) -> TextRange,
}

pub struct ImportLine {
    origin: Origin,
    visibility: Visibility,
    path: ModPath,
    module: ModuleId,
    place: LinePlace,
    brings: Brings,
}

impl ImportLine {
    pub(super) fn of(db: &RootDatabase, import: ImportOrExternCrate) -> Option<Self> {
        let (line, tree) = match import {
            ImportOrExternCrate::Glob(it) => (it.use_, it.idx),
            ImportOrExternCrate::Import(it) => (it.use_, it.idx),
            ImportOrExternCrate::ExternCrate(_) => return None,
        };
        let line = line.lookup(db);
        let tree = use_tree_to_ast(db, line.id, tree);
        let around = Around {
            module: line.container,
            file: line.id.file_id,
            origin: Origin::Code,
            written: &|range| range,
        };
        Self::written(db, &around, &tree)
    }

    pub(super) fn written(
        db: &RootDatabase,
        around: &Around<'_>,
        tree: &ast::UseTree,
    ) -> Option<Self> {
        let Around {
            module,
            file,
            origin,
            written,
        } = *around;
        let context = &mut |range| written_context(db, file, written(range));
        let path = use_path(db, tree, context)?;
        let line = tree.syntax().ancestors().find_map(ast::Use::cast)?;
        let visibility = InFile::new(file, line.visibility());
        Some(Self {
            origin,
            visibility: visibility_from_ast(db, module, visibility),
            brings: Brings::of(tree, &path)?,
            path,
            module,
            place: LinePlace {
                file,
                range: written(tree.syntax().text_range()),
            },
        })
    }

    pub fn is_in_a_text(&self) -> bool {
        match self.origin {
            Origin::Code => false,
            Origin::TextOfAMacro => true,
        }
    }

    pub fn module(&self) -> ModuleId {
        self.module
    }

    pub fn place(&self) -> LinePlace {
        self.place
    }

    pub fn is_wildcard(&self) -> bool {
        match self.brings {
            Brings::OneName(_) | Brings::ItsOwn(_) => false,
            Brings::Everything => true,
        }
    }

    pub fn may_give(&self, name: &Name, space: Namespace) -> bool {
        match (&self.brings, space) {
            (Brings::OneName(own), _) | (Brings::ItsOwn(own), Namespace::Types) => own == name,
            (Brings::ItsOwn(_), Namespace::Values | Namespace::Macros) => false,
            (Brings::Everything, _) => true,
        }
    }

    pub fn takes_the_item(&self) -> bool {
        match self.brings {
            Brings::ItsOwn(_) => true,
            Brings::OneName(_) | Brings::Everything => false,
        }
    }

    pub fn opened_module(&self, db: &RootDatabase) -> Option<ModuleId> {
        let resolver = self.module.resolver(db);
        let path = &self.path;
        let opened = self.is_wildcard().then(|| {
            let opened = resolver.resolve_module_path_in_items(db, path);
            opened.types.map(|item| item.def)
        });
        let opened = opened.flatten()?;
        let ModuleDefId::ModuleId(module) = opened else {
            return None;
        };
        Some(module)
    }

    pub fn is_unresolved(&self, db: &RootDatabase) -> bool {
        let resolver = self.module.resolver(db);
        let named = resolver.resolve_module_path_in_items(db, &self.path);
        named.is_none()
    }

    fn is_declared_open_to(&self, db: &RootDatabase, asking: ModuleId) -> bool {
        let resolver = self.module.resolver(db);
        let taken = resolver.resolve_module_path_in_items(db, &self.path).types;
        taken.is_none_or(|item| {
            let declared = ModuleDef::from(item.def).visibility(db);
            declared.is_visible_from(db, asking)
        })
    }

    pub fn is_open_to(&self, db: &RootDatabase, asking: ModuleId) -> bool {
        let open = self.visibility.is_visible_from(db, asking);
        let closed_item = self.takes_the_item() && !self.is_declared_open_to(db, asking);
        open && !closed_item
    }

    pub fn path_to(&self, name: &Name, rest: &[Name]) -> ModPath {
        let brought = match self.brings {
            Brings::OneName(_) | Brings::ItsOwn(_) => None,
            Brings::Everything => Some(name),
        };
        let names = self.path.segments().iter().chain(brought).chain(rest);
        ModPath::from_segments(self.path.kind, names.cloned())
    }
}

pub fn written_context(db: &RootDatabase, file: HirFileId, range: TextRange) -> SyntaxContext {
    file.span_map(db).span_for_range(range).ctx
}

pub fn use_path(
    db: &RootDatabase,
    tree: &ast::UseTree,
    context: &mut dyn FnMut(TextRange) -> SyntaxContext,
) -> Option<ModPath> {
    let around = tree.syntax().ancestors().take_while(|node| {
        ast::UseTree::can_cast(node.kind()) || ast::UseTreeList::can_cast(node.kind())
    });
    let mut parts = Vec::from_iter(
        around
            .filter_map(ast::UseTree::cast)
            .filter_map(|tree| tree.path()),
    );
    let first = parts.pop()?;
    let first = ModPath::from_src(db, first, context)?;
    parts.into_iter().rev().try_fold(first, |whole, part| {
        let itself = part.syntax().text() == "self";
        if itself {
            return Some(whole);
        }
        let part = ModPath::from_src(db, part, context)?;
        let kind = match (whole.kind, part.kind, whole.segments()) {
            (PathKind::Super(outer), PathKind::Super(inner), []) => PathKind::Super(outer + inner),
            (kind, _, _) => kind,
        };
        let names = whole.segments().iter().chain(part.segments());
        Some(ModPath::from_segments(kind, names.cloned()))
    })
}

pub fn names_itself(tree: &ast::UseTree) -> bool {
    let path = tree.path();
    path.is_some_and(|path| path.syntax().text() == "self")
}
