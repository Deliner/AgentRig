use super::earlier_lets::{Place, last_let};
use hir::{InFile, Semantics};
use hir_def::{
    BlockId, ExpressionStoreOwnerId, GenericDefId, ModuleId,
    expr_store::{
        ExpressionStore,
        scope::{ExprScopes, ScopeId},
    },
    hir::Expr,
    nameres::block_def_map,
    resolver::{HasResolver, Resolver, resolver_for_scope},
};
use ide_db::RootDatabase;
use std::collections::HashMap;
use syntax::{AstNode, SyntaxKind, SyntaxNode, ast};

pub(super) struct Scopes<'d> {
    db: &'d RootDatabase,
    blocks: HashMap<ExpressionStoreOwnerId, HashMap<BlockId, ScopeId>>,
}

impl<'d> Scopes<'d> {
    pub fn new(db: &'d RootDatabase) -> Self {
        let blocks = HashMap::new();
        Self { db, blocks }
    }

    pub fn resolver(
        &mut self,
        semantics: &Semantics<'d, RootDatabase>,
        node: InFile<&SyntaxNode>,
    ) -> Option<Resolver<'d>> {
        let db = self.db;
        let scope = semantics.scope(node.value)?;
        let owner = scope.expression_store_owner();
        let owner = owner.and_then(|owner| ExpressionStoreOwnerId::try_from(owner).ok());
        if let Some(owner) = owner {
            let inside = self.inside(owner, node);
            return Some(inside.unwrap_or_else(|| owner.resolver(db)));
        }
        let generic = scope.generic_def();
        let generic = generic.and_then(|generic| GenericDefId::try_from(generic).ok());
        Some(match generic {
            Some(generic) => generic.resolver(db),
            None => ModuleId::from(scope.module()).resolver(db),
        })
    }

    fn inside(
        &mut self,
        owner: ExpressionStoreOwnerId,
        node: InFile<&SyntaxNode>,
    ) -> Option<Resolver<'d>> {
        let db = self.db;
        let (_, places) = ExpressionStore::with_source_map(db, owner);
        let mut at = node.cloned();
        loop {
            let expression = ast::Expr::cast(at.value.clone());
            let known = expression
                .and_then(|expression| places.node_expr(InFile::new(at.file_id, &expression)))
                .and_then(|known| known.as_expr());
            let seen = known.and_then(|expression| {
                let place = Place { expression, node };
                self.seen_from(owner, &place, &at)
            });
            let found = seen.is_some();
            if found {
                return seen;
            }
            at = outward(db, &at)?;
            let kind = at.value.kind();
            let leaves = ast::Item::can_cast(kind) && kind != SyntaxKind::MACRO_CALL;
            if leaves {
                return None;
            }
        }
    }

    fn seen_from(
        &mut self,
        owner: ExpressionStoreOwnerId,
        place: &Place<'_>,
        at: &InFile<SyntaxNode>,
    ) -> Option<Resolver<'d>> {
        let db = self.db;
        if let Some(scope) = last_let(db, owner, place) {
            return Some(resolver_for_scope(db, owner, Some(scope)));
        }
        let around = at.value != *place.node.value;
        let expression = &ExpressionStore::of(db, owner)[place.expression];
        if let (
            Expr::Block {
                id: Some(block), ..
            },
            true,
        ) = (expression, around)
        {
            return Some(self.of_block(owner, *block));
        }
        let scope = ExprScopes::of(db, owner).scope_for(place.expression)?;
        Some(resolver_for_scope(db, owner, Some(scope)))
    }

    fn of_block(&mut self, owner: ExpressionStoreOwnerId, block: BlockId) -> Resolver<'d> {
        let db = self.db;
        let blocks = self.blocks.entry(owner).or_insert_with(|| {
            let scopes = ExprScopes::of(db, owner);
            let inside = scopes.scope_by_expr().iter().map(|(_, scope)| *scope);
            let inside = inside.flat_map(|scope| scopes.scope_chain(Some(scope)));
            inside
                .filter_map(|scope| Some((scopes.block(scope)?, scope)))
                .collect()
        });
        match blocks.get(&block) {
            Some(scope) => resolver_for_scope(db, owner, Some(*scope)),
            None => block_def_map(db, block).root_module_id().resolver(db),
        }
    }
}

fn outward(db: &RootDatabase, node: &InFile<SyntaxNode>) -> Option<InFile<SyntaxNode>> {
    match node.value.parent() {
        Some(parent) => Some(InFile::new(node.file_id, parent)),
        None => node.file_id.call_node(db),
    }
}
