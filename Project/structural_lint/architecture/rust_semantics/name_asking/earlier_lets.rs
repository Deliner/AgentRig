use hir::InFile;
use hir_def::{
    ExpressionStoreOwnerId,
    expr_store::{
        ExpressionStore,
        scope::{ExprScopes, ScopeId},
    },
    hir::{BindingId, Expr, ExprId, Statement},
};
use ide_db::RootDatabase;
use std::iter::successors;
use syntax::{SyntaxNode, TextRange};

pub(super) struct Place<'n> {
    pub expression: ExprId,
    pub node: InFile<&'n SyntaxNode>,
}

pub(super) fn last_let(
    db: &RootDatabase,
    owner: ExpressionStoreOwnerId,
    place: &Place<'_>,
) -> Option<ScopeId> {
    let (store, places) = ExpressionStore::with_source_map(db, owner);
    let block = successors(Some(place.expression), |around| held(&store[*around])).last()?;
    let Expr::Block { statements, .. } = &store[block] else {
        return None;
    };
    let scopes = ExprScopes::of(db, owner);
    let first = scopes.scope_for(block)?;
    let last = statements.iter().rev().find_map(|statement| {
        let Statement::Let { pat, .. } = statement else {
            return None;
        };
        let declared = places.pat_syntax(*pat).ok()?;
        let earlier = place.is_behind(db, declared.map(|declared| declared.text_range()));
        let mut bound = None;
        store.walk_bindings_in_pat(*pat, |binding| bound = Some(binding));
        bound.filter(|_| earlier)
    });
    Some(declaring(scopes, first, last?))
}

fn held(around: &Expr) -> Option<ExprId> {
    if let Expr::Closure { body, .. } | Expr::Const(body) = around {
        Some(*body)
    } else {
        None
    }
}

impl Place<'_> {
    fn is_behind(&self, db: &RootDatabase, declared: InFile<TextRange>) -> bool {
        let own = self.node.map(SyntaxNode::text_range);
        let ways = calls_around(db, declared).find_map(|declared| {
            let mut around = calls_around(db, own);
            let node = around.find(|node| node.file_id == declared.file_id)?;
            Some(declared.value.end() <= node.value.start())
        });
        ways.unwrap_or(false)
    }
}

fn calls_around(
    db: &RootDatabase,
    place: InFile<TextRange>,
) -> impl Iterator<Item = InFile<TextRange>> {
    successors(Some(place), |place| {
        let call = place.file_id.call_node(db)?;
        Some(call.map(|call| call.text_range()))
    })
}

fn declaring(scopes: &ExprScopes, first: ScopeId, bound: BindingId) -> ScopeId {
    let mut scope = first;
    loop {
        let mut entries = scopes.entries(scope).iter();
        let declares = entries.any(|entry| entry.binding() == bound);
        if declares {
            return scope;
        }
        scope = ScopeId::from_raw((u32::from(scope.into_raw()) + 1).into());
    }
}
