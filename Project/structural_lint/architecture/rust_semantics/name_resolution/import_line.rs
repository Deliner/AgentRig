use hir::{HasVisibility as _, ModuleDef};
use hir_def::{
    Lookup, ModuleId, UseId,
    item_scope::ImportOrExternCrate,
    resolver::HasResolver,
    src::{HasSource, use_tree_to_ast},
    visibility::visibility_from_ast,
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

pub(super) struct ImportLine {
    line: UseId,
    path: ModPath,
    module: ModuleId,
    place: LinePlace,
    brings: Brings,
}

impl ImportLine {
    pub fn of(db: &RootDatabase, import: ImportOrExternCrate) -> Option<Self> {
        let (line, tree) = match import {
            ImportOrExternCrate::Glob(it) => (it.use_, it.idx),
            ImportOrExternCrate::Import(it) => (it.use_, it.idx),
            ImportOrExternCrate::ExternCrate(_) => return None,
        };
        let tree = use_tree_to_ast(db, line.lookup(db).id, tree);
        Self::written(db, line, &tree)
    }

    pub fn written(db: &RootDatabase, line: UseId, tree: &ast::UseTree) -> Option<Self> {
        let place = line.lookup(db);
        let file = place.id.file_id;
        let context = &mut |range| written_context(db, file, range);
        let path = use_path(db, tree, context)?;
        Some(Self {
            line,
            brings: Brings::of(tree, &path)?,
            path,
            module: place.container,
            place: LinePlace {
                file,
                range: tree.syntax().text_range(),
            },
        })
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

    pub fn may_give(&self, name: &Name) -> bool {
        match &self.brings {
            Brings::OneName(own) | Brings::ItsOwn(own) => own == name,
            Brings::Everything => true,
        }
    }

    pub fn takes_the_item(&self) -> bool {
        match self.brings {
            Brings::ItsOwn(_) => true,
            Brings::OneName(_) | Brings::Everything => false,
        }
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
        let written = self.line.lookup(db).source(db).value.visibility();
        let written = InFile::new(self.place.file, written);
        let as_written = visibility_from_ast(db, self.module, written);
        let open = as_written.is_visible_from(db, asking);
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
