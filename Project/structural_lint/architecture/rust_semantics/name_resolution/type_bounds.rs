use super::{
    answer::Sure,
    following::Following,
    module_file::module_file,
    module_lines::{ModuleLines, OwnItem},
    outside_path::certainty,
    question::Question,
};
use hir::{Adt, HasVisibility as _, Impl, Type};
use hir_def::{
    EnumId, GenericDefId, HasModule, ImplId, ModuleDefId, ModuleId, TraitId,
    expr_store::HygieneId,
    hir::{
        generics::{GenericParams, WherePredicate},
        type_ref::{TypeBound, TypeRef},
    },
    nameres::assoc::{ImplItems, TraitItems},
    per_ns::Namespace,
    resolver::{HasResolver, Resolver},
    signatures::ImplSignature,
};
use hir_expand::{mod_path::ModPath, name::Name};
use ide_db::RootDatabase;
use intern::sym;
use std::collections::HashSet;

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Bound {
    pub owner: GenericDefId,
    pub path: ModPath,
    pub taken: Taken,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Taken {
    Here,
    By(Box<Bound>),
    Unsurely,
}

impl Taken {
    fn below(self, names: &[Name]) -> Self {
        match self {
            Self::By(taker) => Self::By(Box::new(taker.below(names))),
            Self::Here | Self::Unsurely => self,
        }
    }

    fn among_others(self) -> Self {
        match self {
            Self::Here => Self::Here,
            Self::By(_) | Self::Unsurely => Self::Unsurely,
        }
    }
}

impl Bound {
    pub(super) fn below(self, names: &[Name]) -> Self {
        let whole = self.path.segments().iter().chain(names).cloned();
        Self {
            owner: self.owner,
            path: ModPath::from_segments(self.path.kind, whole),
            taken: self.taken.below(names),
        }
    }
}

#[derive(Clone, Copy)]
struct ItemOf<'n> {
    parameter: &'n Name,
    item: &'n Name,
}

enum Declares {
    Surely,
    Perhaps,
    Never,
}

struct Givers<'l, 'd> {
    db: &'d RootDatabase,
    lines: &'l mut ModuleLines,
    asking: ModuleId,
    surely: Vec<Bound>,
    perhaps: Vec<Bound>,
    outside: Vec<Bound>,
}

pub fn bounds(
    db: &RootDatabase,
    question: &Question<'_, '_>,
    lines: &mut ModuleLines,
) -> Vec<Bound> {
    let names = question.path.segments();
    let below = question.names_local(db).then_some(names);
    let Some([parameter, item, ..]) = below else {
        return Vec::new();
    };
    let givers = Givers {
        db,
        lines,
        asking: question.resolver.module(),
        surely: Vec::new(),
        perhaps: Vec::new(),
        outside: Vec::new(),
    };
    let bounds = givers.all(question.resolver, ItemOf { parameter, item });
    let bounds = bounds.into_iter();
    bounds.map(|bound| bound.below(&names[1..])).collect()
}

impl Declares {
    fn is_sure(&self) -> bool {
        match self {
            Self::Surely => true,
            Self::Perhaps | Self::Never => false,
        }
    }
}

impl Givers<'_, '_> {
    fn all(mut self, resolver: &Resolver<'_>, asked: ItemOf<'_>) -> Vec<Bound> {
        let db = self.db;
        let owners = Vec::from_iter(resolver.all_generic_params().map(|(_, owner)| owner));
        let mut written = Vec::new();
        let of_itself = *asked.parameter == itself();
        if of_itself {
            let mut own = owners.iter();
            let own = own.any(|owner| declares(db, *owner, asked.item).is_sure());
            if own {
                return Vec::new();
            }
            for owner in &owners {
                written.extend(self.of_the_header(*owner, asked.item));
            }
        }
        for owner in owners {
            written.extend(bounding(db, owner, asked.parameter));
        }
        self.weigh(written, asked.item);
        match self.surely.is_empty() {
            true => self.supposed(),
            false => self.surely,
        }
    }

    fn supposed(self) -> Vec<Bound> {
        let supposed = self.perhaps.iter().chain(&self.outside);
        let ways = HashSet::<&Taken>::from_iter(supposed.map(|bound| &bound.taken));
        let only_way = ways.len() == 1;
        let outside = self.outside.iter().cloned().map(|bound| match only_way {
            true => bound,
            false => Bound {
                taken: bound.taken.among_others(),
                ..bound
            },
        });
        self.perhaps.iter().cloned().chain(outside).collect()
    }

    fn of_the_header(&mut self, owner: GenericDefId, item: &Name) -> Vec<Bound> {
        let GenericDefId::ImplId(written) = owner else {
            return Vec::new();
        };
        let Header {
            subject,
            implemented,
        } = Header::of(self.db, written);
        let by_the_type = self.its_type_gives(written, item);
        let implemented = implemented.filter(|_| !by_the_type);
        let implemented = implemented.map(|path| Bound {
            owner,
            path,
            taken: Taken::Here,
        });
        let mut found = Vec::from_iter(implemented);
        let Some(path) = subject else {
            return found;
        };
        if let Some(parameter) = path.as_ident() {
            found.extend(bounding(self.db, owner, parameter));
        }
        self.perhaps.push(Bound {
            owner,
            path,
            taken: Taken::Here,
        });
        found
    }

    fn its_type_gives(&mut self, written: ImplId, item: &Name) -> bool {
        let db = self.db;
        let subject = Impl::from(written).self_ty(db);
        let own = self.lines.own_items(db, &subject);
        let asking = hir::Module::from(self.asking);
        let mut named = own.get(item).into_iter().flatten();
        let is_taken = named.any(|OwnItem { block, item }| {
            let fitting = block.self_ty(db).instantiate_with_errors(db);
            subject.could_unify_with(db, &fitting) && item.is_visible_from(db, asking)
        });
        is_taken || has_variant(db, &subject, item)
    }

    fn weigh(&mut self, mut written: Vec<Bound>, item: &Name) {
        let mut named_here = HashSet::new();
        let mut takers = Vec::new();
        let mut read = HashSet::new();
        while let Some(bound) = written.pop() {
            let fresh = read.insert(bound.clone());
            let named = fresh.then(|| self.weighed(&bound, item)).flatten();
            if let Some(Weighed { named, parents }) = named {
                named_here.insert(named);
                let declaring = module_file(self.db, named.module(self.db));
                match declaring == module_file(self.db, self.asking) {
                    true => written.extend(parents),
                    false => takers.push(Taker { bound, parents }),
                }
            }
        }
        for Taker { bound, parents } in takers {
            let mut met = named_here.clone();
            let mut waiting = parents;
            while let Some(parent) = waiting.pop() {
                let taken = Taken::By(Box::new(bound.clone()));
                let parent = Bound { taken, ..parent };
                let named = self.own_trait(&parent);
                let fresh = named.is_none_or(|named| met.insert(named));
                let weighed = fresh.then(|| self.weighed(&parent, item)).flatten();
                waiting.extend(weighed.into_iter().flat_map(|weighed| weighed.parents));
            }
        }
    }

    fn weighed(&mut self, bound: &Bound, item: &Name) -> Option<Weighed> {
        let Some(named) = self.own_trait(bound) else {
            self.outside.push(bound.clone());
            return None;
        };
        let owner: GenericDefId = named.into();
        let parents = match declares(self.db, owner, item) {
            Declares::Surely => {
                self.surely.push(bound.clone());
                Vec::new()
            }
            Declares::Perhaps => {
                self.perhaps.push(bound.clone());
                bounding(self.db, owner, &itself())
            }
            Declares::Never => bounding(self.db, owner, &itself()),
        };
        Some(Weighed { named, parents })
    }

    fn own_trait(&mut self, bound: &Bound) -> Option<TraitId> {
        let db = self.db;
        let resolver = bound.owner.resolver(db);
        let question = Question {
            resolver: &resolver,
            path: bound.path.clone(),
            space: Namespace::Types,
            hygiene: HygieneId::ROOT,
            line: None,
            last_writers: &[],
            judge: None,
        };
        let following = Following::new(db, resolver.module(), &mut *self.lines);
        let named = following.definition(&question)?;
        let ModuleDefId::TraitId(own) = named else {
            return None;
        };
        (certainty(db, named) < Sure::Outside).then_some(own)
    }
}

struct Weighed {
    named: TraitId,
    parents: Vec<Bound>,
}

struct Taker {
    bound: Bound,
    parents: Vec<Bound>,
}

fn bounding(db: &RootDatabase, owner: GenericDefId, parameter: &Name) -> Vec<Bound> {
    let paths = written_bounds(db, owner, parameter).into_iter();
    let bounds = paths.map(|path| Bound {
        owner,
        path,
        taken: Taken::Here,
    });
    bounds.collect()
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

fn has_variant(db: &RootDatabase, subject: &Type<'_>, item: &Name) -> bool {
    match subject.as_adt() {
        Some(Adt::Enum(subject)) => {
            let variants = EnumId::from(subject).enum_variants(db);
            variants.variant(item).is_some()
        }
        Some(Adt::Struct(_) | Adt::Union(_)) | None => false,
    }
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

fn written_bounds(db: &RootDatabase, owner: GenericDefId, parameter: &Name) -> Vec<ModPath> {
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
