use hir::HirFileId;
use hir_def::{AdtId, AssocItemLoc, ItemContainerId, Lookup, ModuleDefId};
use hir_expand::AstId;
use ide_db::RootDatabase;
use span::AstIdNode;
use syntax::{
    AstNode, TextRange,
    ast::{HasName, HasVisibility, VisibilityKind},
};

pub(super) struct Offered {
    pub name: String,
    pub file: HirFileId,
    pub range: TextRange,
}

impl Offered {
    pub fn of(db: &RootDatabase, item: ModuleDefId) -> Option<Self> {
        match item {
            ModuleDefId::FunctionId(it) => Self::in_module(db, it.lookup(db)),
            ModuleDefId::ConstId(it) => Self::in_module(db, it.lookup(db)),
            ModuleDefId::StaticId(it) => Self::in_module(db, it.lookup(db)),
            ModuleDefId::TypeAliasId(it) => Self::in_module(db, it.lookup(db)),
            ModuleDefId::TraitId(it) => Self::written(db, it.lookup(db).id),
            ModuleDefId::AdtId(AdtId::StructId(it)) => Self::written(db, it.lookup(db).id),
            ModuleDefId::AdtId(AdtId::UnionId(it)) => Self::written(db, it.lookup(db).id),
            ModuleDefId::AdtId(AdtId::EnumId(it)) => Self::written(db, it.lookup(db).id),
            ModuleDefId::ModuleId(_)
            | ModuleDefId::EnumVariantId(_)
            | ModuleDefId::BuiltinType(_)
            | ModuleDefId::MacroId(_) => None,
        }
    }

    fn in_module<N>(db: &RootDatabase, item: &AssocItemLoc<N>) -> Option<Self>
    where
        N: AstIdNode + HasName + HasVisibility,
    {
        match item.container {
            ItemContainerId::ModuleId(_) => Self::written(db, item.id),
            ItemContainerId::ExternBlockId(_)
            | ItemContainerId::ImplId(_)
            | ItemContainerId::TraitId(_) => None,
        }
    }

    fn written<N>(db: &RootDatabase, item: AstId<N>) -> Option<Self>
    where
        N: AstIdNode + HasName + HasVisibility,
    {
        let made_by_a_macro = item.file_id.macro_file().is_some();
        if made_by_a_macro {
            return None;
        }
        let node = item.to_node(db);
        let visibility = node.visibility()?;
        let name = node.name()?;
        let VisibilityKind::Pub = visibility.kind() else {
            return None;
        };
        Some(Self {
            name: name.text().to_string(),
            file: item.file_id,
            range: visibility.syntax().text_range(),
        })
    }
}
