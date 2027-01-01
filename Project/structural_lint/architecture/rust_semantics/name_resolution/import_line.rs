use hir::{HasVisibility as _, ModuleDef};
use hir_def::{
    ModuleDefId, ModuleId,
    per_ns::{Namespace, PerNs},
    resolver::{HasResolver, Resolver},
    visibility::{Visibility, visibility_from_ast},
};
use hir_expand::{
    HirFileId, InFile,
    mod_path::{ModPath, PathKind},
    name::{AsName, Name},
};
use ide_db::RootDatabase;
use span::SyntaxContext;
use std::sync::Arc;
use syntax::{
    AstNode, TextRange,
    ast::{self, HasName, HasVisibility},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LinePlace {
    pub file: HirFileId,
    pub range: TextRange,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct LineWords {
    path: Arc<[Name]>,
    own_name: Option<Name>,
}

impl LineWords {
    pub fn of(tree: &ast::UseTree, path: &ModPath) -> Self {
        let own_name = Brings::of(tree, path).and_then(|brings| brings.own_name().cloned());
        Self {
            path: path.segments().into(),
            own_name,
        }
    }

    pub fn own_name(&self) -> Option<&Name> {
        self.own_name.as_ref()
    }
}

enum Brings {
    OneName(Name),
    ItsOwn(Name),
    Unnamed,
    Everything,
}

impl Brings {
    fn of(tree: &ast::UseTree, path: &ModPath) -> Option<Self> {
        let wildcard = tree.star_token().is_some();
        if wildcard {
            return Some(Self::Everything);
        }
        let name = match tree.rename() {
            Some(rename) if rename.underscore_token().is_some() => return Some(Self::Unnamed),
            Some(rename) => rename.name()?.as_name(),
            None => path.segments().last()?.clone(),
        };
        Some(match names_itself(tree) {
            true => Self::ItsOwn(name),
            false => Self::OneName(name),
        })
    }

    fn own_name(&self) -> Option<&Name> {
        match self {
            Self::OneName(own) | Self::ItsOwn(own) => Some(own),
            Self::Unnamed | Self::Everything => None,
        }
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
    parts: Vec<TextRange>,
    words: LineWords,
    brings: Brings,
}

impl ImportLine {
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
        let parts = written_parts(tree);
        Some(Self {
            origin,
            visibility: visibility_from_ast(db, module, visibility),
            words: LineWords::of(tree, &path),
            brings: Brings::of(tree, &path)?,
            path,
            module,
            place: LinePlace {
                file,
                range: written(tree.syntax().text_range()),
            },
            parts: parts
                .map(|part| written(part.syntax().text_range()))
                .collect(),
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

    pub fn is_written_by(&self, word: TextRange) -> bool {
        self.parts.iter().any(|part| part.contains_range(word))
    }

    pub fn words(&self) -> &LineWords {
        &self.words
    }

    pub fn begins_with(&self, name: &Name) -> bool {
        self.path.segments().first() == Some(name)
    }

    pub fn begins_with_its_own(&self, name: &Name) -> bool {
        match self.path.kind {
            PathKind::Plain => self.begins_with(name),
            PathKind::Super(_) | PathKind::Crate | PathKind::Abs | PathKind::DollarCrate(_) => {
                false
            }
        }
    }

    pub fn is_wildcard(&self) -> bool {
        match self.brings {
            Brings::OneName(_) | Brings::ItsOwn(_) | Brings::Unnamed => false,
            Brings::Everything => true,
        }
    }

    pub fn is_unnamed(&self) -> bool {
        match self.brings {
            Brings::Unnamed => true,
            Brings::OneName(_) | Brings::ItsOwn(_) | Brings::Everything => false,
        }
    }

    pub fn is_public(&self) -> bool {
        match self.visibility {
            Visibility::Public => true,
            Visibility::Module(..) | Visibility::PubCrate(_) => false,
        }
    }

    pub fn path(&self) -> &ModPath {
        &self.path
    }

    pub fn own_name(&self) -> Option<&Name> {
        self.brings.own_name()
    }

    pub fn may_give(&self, name: &Name, space: Namespace) -> bool {
        match (&self.brings, space) {
            (Brings::OneName(own), _) | (Brings::ItsOwn(own), Namespace::Types) => own == name,
            (Brings::ItsOwn(_), Namespace::Values | Namespace::Macros) | (Brings::Unnamed, _) => {
                false
            }
            (Brings::Everything, _) => true,
        }
    }

    pub fn takes_the_item(&self) -> bool {
        match self.brings {
            Brings::ItsOwn(_) => true,
            Brings::OneName(_) | Brings::Unnamed | Brings::Everything => false,
        }
    }

    pub fn listed(&self, db: &RootDatabase) -> Option<ModuleDefId> {
        let resolver = self.module.resolver(db);
        let named = listed_items(db, &resolver, &self.path);
        named.types.map(|item| item.def)
    }

    pub fn is_unresolved(&self, db: &RootDatabase) -> bool {
        let resolver = self.module.resolver(db);
        let named = listed_items(db, &resolver, &self.path);
        named.is_none()
    }

    pub fn is_declared_open_to(&self, db: &RootDatabase, asking: ModuleId) -> bool {
        let resolver = self.module.resolver(db);
        let taken = listed_items(db, &resolver, &self.path).types;
        taken.is_none_or(|item| is_declared_open(db, item.def, asking))
    }

    pub fn is_open_to(&self, db: &RootDatabase, asking: ModuleId) -> bool {
        let open = self.visibility.is_visible_from(db, asking);
        let closed_item = self.takes_the_item() && !self.is_declared_open_to(db, asking);
        open && !closed_item
    }

    pub fn path_to(&self, name: &Name, rest: &[Name]) -> ModPath {
        let brought = match self.brings {
            Brings::OneName(_) | Brings::ItsOwn(_) | Brings::Unnamed => None,
            Brings::Everything => Some(name),
        };
        let names = self.path.segments().iter().chain(brought).chain(rest);
        ModPath::from_segments(self.path.kind, names.cloned())
    }
}

fn is_declared_open(db: &RootDatabase, definition: ModuleDefId, asking: ModuleId) -> bool {
    let declared = ModuleDef::from(definition).visibility(db);
    declared.is_visible_from(db, asking)
}

pub(super) fn listed_items(db: &RootDatabase, resolver: &Resolver<'_>, path: &ModPath) -> PerNs {
    let as_a_whole = || resolver.resolve_module_path_in_items(db, path);
    let (PathKind::Plain, [first, rest @ ..]) = (path.kind, path.segments()) else {
        return as_a_whole();
    };
    let goes_on = !rest.is_empty();
    let first = ModPath::from_segments(PathKind::Plain, [first.clone()]);
    let first = goes_on.then(|| resolver.resolve_module_path_in_items(db, &first).types);
    let Some(ModuleDefId::ModuleId(module)) = first.flatten().map(|item| item.def) else {
        return as_a_whole();
    };
    let rest = ModPath::from_segments(PathKind::SELF, rest.iter().cloned());
    module.resolver(db).resolve_module_path_in_items(db, &rest)
}

pub fn written_context(db: &RootDatabase, file: HirFileId, range: TextRange) -> SyntaxContext {
    file.span_map(db).span_for_range(range).ctx
}

pub fn use_path(
    db: &RootDatabase,
    tree: &ast::UseTree,
    context: &mut dyn FnMut(TextRange) -> SyntaxContext,
) -> Option<ModPath> {
    let mut parts = Vec::from_iter(written_parts(tree));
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

fn written_parts(tree: &ast::UseTree) -> impl Iterator<Item = ast::Path> {
    let around = tree.syntax().ancestors().take_while(|node| {
        ast::UseTree::can_cast(node.kind()) || ast::UseTreeList::can_cast(node.kind())
    });
    let trees = around.filter_map(ast::UseTree::cast);
    trees.filter_map(|tree| tree.path())
}

pub fn names_itself(tree: &ast::UseTree) -> bool {
    let path = tree.path();
    path.is_some_and(|path| path.syntax().text() == "self")
}
