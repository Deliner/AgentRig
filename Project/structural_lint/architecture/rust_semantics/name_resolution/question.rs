use super::{
    import_line::LinePlace,
    type_bounds::{Bound, bounds},
    unseen_names::scopes,
};
use hir_def::{
    ModuleDefId, ModuleId,
    builtin_type::BuiltinType,
    expr_store::{HygieneId, path::Path},
    per_ns::Namespace,
    resolver::{ResolveValueResult, Resolver, TypeNs, ValueNs},
};
use hir_expand::mod_path::{ModPath, PathKind};
use ide_db::RootDatabase;
use intern::Interned;

pub struct Question<'r, 'd> {
    pub resolver: &'r Resolver<'d>,
    pub path: ModPath,
    pub space: Namespace,
    pub hygiene: HygieneId,
    pub line: Option<LinePlace>,
    pub last_writers: &'r [ModuleId],
}

pub(super) enum Start {
    AnyName,
    Module(ModuleId),
    Nowhere,
}

impl Question<'_, '_> {
    pub(super) fn asking(&self, left: usize) -> ModuleId {
        let writer = self.last_writers.get(left).copied();
        writer.unwrap_or(self.resolver.module())
    }

    pub(super) fn writers(&self, db: &RootDatabase, last: usize) -> Vec<ModuleId> {
        let own = self.resolver.module();
        let mut around = scopes(db, own).into_iter();
        let own = around.find(|module| !module.is_block_module(db));
        let earlier = self.last_writers.iter().copied();
        earlier.chain(own.into_iter().cycle()).take(last).collect()
    }

    pub(super) fn start(&self, db: &RootDatabase) -> Start {
        let bare = self.path.segments().is_empty();
        match self.path.kind {
            PathKind::Plain | PathKind::Abs if bare => Start::Nowhere,
            PathKind::Plain | PathKind::Abs => Start::AnyName,
            PathKind::Super(_) | PathKind::Crate | PathKind::DollarCrate(_) => {
                let start = ModPath::from_segments(self.path.kind, []);
                let start = self.resolver.resolve_module_path_in_items(db, &start);
                let Some(ModuleDefId::ModuleId(module)) = start.types.map(|item| item.def) else {
                    return Start::Nowhere;
                };
                Start::Module(module)
            }
        }
    }

    pub fn names_local(&self, db: &RootDatabase) -> bool {
        let in_code = self.line.is_none() && is_plain(&self.path);
        match self.space {
            Namespace::Macros => false,
            Namespace::Values if is_one_word(&self.path) => in_code && self.local_value(db),
            Namespace::Values | Namespace::Types => in_code && self.local_type(db),
        }
    }

    pub(super) fn names_a_primitive(&self) -> bool {
        let below = is_plain(&self.path) && !is_one_word(&self.path);
        let first = self.path.segments().first();
        let primitive = first.is_some_and(|name| BuiltinType::by_name(name).is_some());
        below && primitive && self.line.is_none()
    }

    pub fn bounds(&self, db: &RootDatabase) -> Vec<Bound> {
        let names = self.path.segments().split_first();
        let below = names.filter(|(_, rest)| !rest.is_empty() && self.names_local(db));
        let Some((parameter, rest)) = below else {
            return Vec::new();
        };
        let owners = self.resolver.all_generic_params();
        let bounds = owners.flat_map(|(_, owner)| bounds(db, owner, parameter));
        let bounds = bounds.map(|Bound { owner, path }| {
            let names = path.segments().iter().chain(rest).cloned();
            let path = ModPath::from_segments(path.kind, names);
            Bound { owner, path }
        });
        bounds.collect()
    }

    fn first(&self) -> Path {
        let first = self.path.segments().iter().take(1).cloned();
        let first = ModPath::from_segments(PathKind::Plain, first);
        Path::BarePath(Interned::new(first))
    }

    fn local_value(&self, db: &RootDatabase) -> bool {
        let first = self.first();
        let value = self
            .resolver
            .resolve_path_in_value_ns(db, &first, self.hygiene);
        let Some(ResolveValueResult::ValueNs(value)) = value else {
            return false;
        };
        match value {
            ValueNs::LocalBinding(_) | ValueNs::GenericParam(_) | ValueNs::ImplSelf(_) => true,
            ValueNs::FunctionId(_)
            | ValueNs::ConstId(_)
            | ValueNs::StaticId(_)
            | ValueNs::StructId(_)
            | ValueNs::EnumVariantId(_) => false,
        }
    }

    fn local_type(&self, db: &RootDatabase) -> bool {
        let named = self.resolver.resolve_path_in_type_ns(db, &self.first());
        named.is_some_and(|(named, ..)| match named {
            TypeNs::GenericParam(_) | TypeNs::SelfType(_) | TypeNs::AdtSelfType(_) => true,
            TypeNs::AdtId(_)
            | TypeNs::EnumVariantId(_)
            | TypeNs::TypeAliasId(_)
            | TypeNs::BuiltinType(_)
            | TypeNs::TraitId(_)
            | TypeNs::ModuleId(_) => false,
        })
    }
}

pub fn asks_the_caller(path: &ModPath) -> bool {
    match path.kind {
        PathKind::Plain | PathKind::SELF => true,
        PathKind::Super(_) | PathKind::Crate | PathKind::Abs | PathKind::DollarCrate(_) => false,
    }
}

pub(super) fn is_plain(path: &ModPath) -> bool {
    match path.kind {
        PathKind::Plain => true,
        PathKind::Super(_) | PathKind::Crate | PathKind::Abs | PathKind::DollarCrate(_) => false,
    }
}

pub fn is_one_word(path: &ModPath) -> bool {
    path.as_ident().is_some()
}
