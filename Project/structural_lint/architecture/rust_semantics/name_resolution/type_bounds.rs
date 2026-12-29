use super::{module_file::module_file, outside_path::is_outside};
use hir_def::{
    GenericDefId, HasModule, ImplId, ModuleDefId, ModuleId, TraitId,
    hir::{
        generics::{GenericParams, WherePredicate},
        type_ref::{TypeBound, TypeRef},
    },
    nameres::assoc::{ImplItems, TraitItems},
    resolver::{HasResolver, Resolver},
    signatures::ImplSignature,
};
use hir_expand::{mod_path::ModPath, name::Name};
use ide_db::RootDatabase;
use intern::sym;
use std::collections::HashSet;

#[derive(Clone)]
pub struct Bound {
    pub owner: GenericDefId,
    pub path: ModPath,
    pub taken_by: Option<Box<Bound>>,
}

impl Bound {
    pub(super) fn below(self, names: &[Name]) -> Self {
        let whole = self.path.segments().iter().chain(names).cloned();
        let taken_by = self.taken_by.map(|taker| Box::new(taker.below(names)));
        Self {
            path: ModPath::from_segments(self.path.kind, whole),
            taken_by,
            ..self
        }
    }

    fn taker(&self) -> Box<Self> {
        let taker = self.taken_by.clone();
        taker.unwrap_or_else(|| Box::new(self.clone()))
    }
}

#[derive(Clone, Copy)]
pub(super) struct ItemOf<'n> {
    pub parameter: &'n Name,
    pub item: &'n Name,
}

enum Declares {
    Surely,
    Perhaps,
    Never,
}

struct Givers<'d> {
    db: &'d RootDatabase,
    asking: ModuleId,
    surely: Vec<Bound>,
    perhaps: Vec<Bound>,
    read: HashSet<TraitId>,
}

pub(super) fn givers(db: &RootDatabase, resolver: &Resolver<'_>, asked: ItemOf<'_>) -> Vec<Bound> {
    let owners = Vec::from_iter(resolver.all_generic_params().map(|(_, owner)| owner));
    let mut givers = Givers {
        db,
        asking: resolver.module(),
        surely: Vec::new(),
        perhaps: Vec::new(),
        read: HashSet::new(),
    };
    let of_itself = *asked.parameter == itself();
    if of_itself {
        let own = owners
            .iter()
            .any(|owner| declares(db, *owner, asked.item).is_sure());
        if own {
            return Vec::new();
        }
        for owner in &owners {
            givers.of_the_header(*owner, asked.item);
        }
    }
    for owner in owners {
        givers.bounding(owner, asked, None);
    }
    match givers.surely.is_empty() {
        true => givers.perhaps,
        false => givers.surely,
    }
}

impl Declares {
    fn is_sure(&self) -> bool {
        match self {
            Self::Surely => true,
            Self::Perhaps | Self::Never => false,
        }
    }
}

impl Givers<'_> {
    fn of_the_header(&mut self, owner: GenericDefId, item: &Name) {
        let GenericDefId::ImplId(written) = owner else {
            return;
        };
        let Header {
            subject,
            implemented,
        } = Header::of(self.db, written);
        if let Some(path) = implemented {
            let taken_by = None;
            let bound = Bound {
                owner,
                path,
                taken_by,
            };
            self.weigh(bound, item);
        }
        let Some(path) = subject else {
            return;
        };
        if let Some(parameter) = path.as_ident() {
            self.bounding(owner, ItemOf { parameter, item }, None);
        }
        self.perhaps.push(Bound {
            owner,
            path,
            taken_by: None,
        });
    }

    fn bounding(&mut self, owner: GenericDefId, asked: ItemOf<'_>, taken_by: Option<Box<Bound>>) {
        for path in bounds(self.db, owner, asked.parameter) {
            let taken_by = taken_by.clone();
            let bound = Bound {
                owner,
                path,
                taken_by,
            };
            self.weigh(bound, asked.item);
        }
    }

    fn weigh(&mut self, bound: Bound, item: &Name) {
        let Some(named) = own_trait(self.db, &bound) else {
            self.perhaps.push(bound);
            return;
        };
        let is_known = !self.read.insert(named);
        if is_known {
            return;
        }
        let owner: GenericDefId = named.into();
        let declaring = module_file(self.db, named.module(self.db));
        let elsewhere = declaring != module_file(self.db, self.asking);
        let taken_by = elsewhere.then(|| bound.taker());
        match declares(self.db, owner, item) {
            Declares::Surely => return self.surely.push(bound),
            Declares::Perhaps => self.perhaps.push(bound),
            Declares::Never => {}
        }
        let parameter = &itself();
        self.bounding(owner, ItemOf { parameter, item }, taken_by);
    }
}

struct Header {
    subject: Option<ModPath>,
    implemented: Option<ModPath>,
}

impl Header {
    fn of(db: &RootDatabase, written: ImplId) -> Self {
        let signature = ImplSignature::of(db, written);
        let store = &signature.store;
        let implemented = signature.target_trait.as_ref();
        let implemented = implemented.and_then(|named| store[named.path].mod_path());
        Self {
            subject: written_path(&store[signature.self_ty]).cloned(),
            implemented: implemented.cloned(),
        }
    }
}

fn itself() -> Name {
    Name::new_symbol_root(sym::Self_)
}

fn own_trait(db: &RootDatabase, bound: &Bound) -> Option<TraitId> {
    let resolver = bound.owner.resolver(db);
    let named = resolver.resolve_module_path_in_items(db, &bound.path);
    let ModuleDefId::TraitId(named) = named.types?.def else {
        return None;
    };
    let foreign = is_outside(db, hir::Trait::from(named).module(db).krate(db).into());
    (!foreign).then_some(named)
}

fn declares(db: &RootDatabase, owner: GenericDefId, item: &Name) -> Declares {
    let (items, calls) = match owner {
        GenericDefId::TraitId(id) => {
            let (TraitItems { items, macro_calls }, unread) =
                TraitItems::query_with_diagnostics(db, id);
            (items, macro_calls.len() + unread.iter().count())
        }
        GenericDefId::ImplId(id) => {
            let (ImplItems { items, macro_calls }, unread) = ImplItems::of(db, id);
            (items, macro_calls.len() + unread.iter().count())
        }
        GenericDefId::AdtId(_)
        | GenericDefId::ConstId(_)
        | GenericDefId::FunctionId(_)
        | GenericDefId::StaticId(_)
        | GenericDefId::TypeAliasId(_) => return Declares::Never,
    };
    let declared = items.iter().any(|(name, _)| name == item);
    match (declared, calls) {
        (true, _) => Declares::Surely,
        (false, 0) => Declares::Never,
        (false, _) => Declares::Perhaps,
    }
}

fn bounds(db: &RootDatabase, owner: GenericDefId, parameter: &Name) -> Vec<ModPath> {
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
            (bounded == parameter).then_some(path)
        });
    bounds.collect()
}

fn bounded<'g>(parameters: &'g GenericParams, target: &'g TypeRef) -> Option<&'g Name> {
    let TypeRef::TypeParam(id) = target else {
        return written_path(target)?.as_ident();
    };
    parameters[id.local_id()].name()
}

fn written_path(target: &TypeRef) -> Option<&ModPath> {
    match target {
        TypeRef::Path(path) => path.mod_path(),
        TypeRef::Never
        | TypeRef::TypeParam(_)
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
