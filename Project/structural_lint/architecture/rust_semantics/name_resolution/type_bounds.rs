use hir_def::{
    GenericDefId,
    hir::{
        generics::{GenericParams, WherePredicate},
        type_ref::{TypeBound, TypeRef},
    },
};
use hir_expand::{mod_path::ModPath, name::Name};
use ide_db::RootDatabase;

pub struct Bound {
    pub owner: GenericDefId,
    pub path: ModPath,
}

pub(super) fn bounds(db: &RootDatabase, owner: GenericDefId, parameter: &Name) -> Vec<Bound> {
    let (parameters, store) = GenericParams::with_store(db, owner);
    let bounds = parameters
        .where_predicates()
        .iter()
        .filter_map(|predicate| {
            let WherePredicate::TypeBound { target, bound, .. } = predicate else {
                return None;
            };
            let bounded = bounded(parameters, &store[*target])?;
            let path = match bound {
                TypeBound::Path(path, _) | TypeBound::ForLifetime(_, path) => {
                    store[*path].mod_path()?
                }
                TypeBound::Lifetime(_) | TypeBound::Use(_) | TypeBound::Error => return None,
            };
            let path = path.clone();
            (bounded == parameter).then_some(Bound { owner, path })
        });
    bounds.collect()
}

fn bounded<'g>(parameters: &'g GenericParams, target: &'g TypeRef) -> Option<&'g Name> {
    match target {
        TypeRef::Path(path) => path.mod_path()?.as_ident(),
        TypeRef::TypeParam(id) => parameters[id.local_id()].name(),
        TypeRef::Never
        | TypeRef::Placeholder
        | TypeRef::Tuple(_)
        | TypeRef::RawPtr(..)
        | TypeRef::Reference(_)
        | TypeRef::Array(_)
        | TypeRef::Slice(_)
        | TypeRef::Fn(_)
        | TypeRef::ImplTrait(_)
        | TypeRef::DynTrait(_)
        | TypeRef::PatternType(..)
        | TypeRef::Error => None,
    }
}
