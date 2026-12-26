use super::name_query::{Binding, Kind, Located, Query, Wanted};
use super::resolver::{Followed, Glob, Rust};
use crate::structural_lint::architecture::extraction::{PathEnd, RustImport};
use anyhow::Result;
use std::collections::HashSet;

enum Declared {
    Open(Located),
    Closed,
    Absent,
}

impl Declared {
    fn of(kind: Kind, seen: Option<Located>) -> Self {
        match (seen, kind) {
            (Some(found), _) => Self::Open(found),
            (None, Kind::Container) => Self::Closed,
            (None, Kind::Item) => Self::Absent,
        }
    }
}

// DECISION: D136
#[derive(Default)]
pub(super) struct Reached<'s> {
    pub(super) sources: Vec<&'s Located>,
    found: Option<Located>,
    visited: HashSet<(Vec<String>, Option<Vec<String>>)>,
}

impl<'a> Rust<'a> {
    pub(super) fn bound(
        &self,
        binding: Binding<'_>,
        query: &mut Query<'_>,
    ) -> Result<Option<Located>> {
        match self.declared(binding, query)? {
            Declared::Open(found) => Ok(Some(found)),
            Declared::Closed => Ok(None),
            Declared::Absent => self.brought(binding, query),
        }
    }

    fn declared(&self, binding: Binding<'_>, query: &mut Query<'_>) -> Result<Declared> {
        let Binding { module, kind, .. } = binding;
        let key = binding.key();
        let submodule = self.modules.get(&key).filter(|_| kind.takes_modules());
        if let Some(submodule) = submodule {
            let visible = query.inside(module) || !submodule.private;
            let seen = visible.then_some(Located::Module(key));
            return Ok(Declared::of(kind, seen));
        }
        let items = self.items.get(&key).into_iter().flatten();
        let items: Vec<_> = items.filter(|item| kind.takes(item)).collect();
        let own = !items.is_empty();
        if own {
            let visible = items.iter().any(|item| query.sees(module, item.access));
            let seen = visible.then(|| Located::Item(module.to_vec()));
            match Declared::of(kind, seen) {
                Declared::Absent => {}
                known @ (Declared::Open(_) | Declared::Closed) => return Ok(known),
            }
        }
        self.imported(binding, query)
    }

    fn imported(&self, binding: Binding<'_>, query: &mut Query<'_>) -> Result<Declared> {
        let Binding { module, kind, .. } = binding;
        let key = binding.key();
        let import = self.imports.get(&key);
        let Some(import) = import.filter(|import| brings(import, kind)) else {
            return Ok(Declared::Absent);
        };
        let alias = key.join("::");
        let wanted = Wanted::only(&import.path, kind);
        let Some(found) = query.once(key, kind, |query| self.path(module, wanted, query)) else {
            query.fail(format!("cyclic Rust import alias {alias}"));
            return Ok(Declared::Absent);
        };
        let Some(found) = found? else {
            return Ok(Declared::Absent);
        };
        let visible = query.sees(module, import.access);
        let seen = visible.then(|| self.reexport(module, found, query));
        Ok(Declared::of(kind, seen))
    }

    // DECISION: D136
    pub(super) fn brought(
        &self,
        binding: Binding<'_>,
        query: &mut Query<'_>,
    ) -> Result<Option<Located>> {
        let found = self.reached(binding, query)?.found;
        Ok(found.map(|found| self.reexport(binding.module, found, query)))
    }

    // DECISION: D136
    pub(super) fn reached(
        &self,
        binding: Binding<'_>,
        query: &mut Query<'_>,
    ) -> Result<Reached<'_>> {
        let key = [binding.module, &["*".to_owned(), binding.name.to_owned()]].concat();
        let mut reached = Reached::default();
        query
            .once(key, binding.kind, |query| {
                self.reach(binding, query, &mut reached)
            })
            .transpose()?;
        Ok(reached)
    }

    // DECISION: D136
    fn reach<'s>(
        &'s self,
        binding: Binding<'_>,
        query: &mut Query<'_>,
        reached: &mut Reached<'s>,
    ) -> Result<()> {
        for glob in self.visible_globs(binding.module, query) {
            let source = match &glob.followed {
                Followed::Found(source) => source,
                Followed::Skipped => continue,
                Followed::Unresolved(reason) => {
                    query.fail(reason.clone());
                    continue;
                }
            };
            reached.sources.push(source);
            if let Some(module) = source.module() {
                let inner = Binding { module, ..binding };
                query.through(binding.module, |query| self.enter(inner, query, reached))?;
            }
            let settled = reached.found.is_some();
            if settled {
                break;
            }
        }
        Ok(())
    }

    // DECISION: D136
    fn enter<'s>(
        &'s self,
        binding: Binding<'_>,
        query: &mut Query<'_>,
        reached: &mut Reached<'s>,
    ) -> Result<()> {
        let visit = (binding.module.to_vec(), query.viewer.clone());
        let fresh = reached.visited.insert(visit);
        if fresh {
            match self.declared(binding, query)? {
                Declared::Open(found) => reached.found = Some(found),
                Declared::Closed => {}
                Declared::Absent => self.reach(binding, query, reached)?,
            }
        }
        Ok(())
    }

    // DECISION: D136
    fn visible_globs(&self, module: &[String], query: &Query<'_>) -> Vec<&Glob<'a>> {
        let globs = self.globs.get(module).into_iter().flatten();
        globs
            .filter(|glob| query.sees(module, glob.import.access))
            .collect()
    }

    pub(super) fn binds(&self, binding: Binding<'_>) -> bool {
        let key = binding.key();
        let mut items = self.items.get(&key).into_iter().flatten();
        self.modules.contains_key(&key)
            || self.imports.contains_key(&key)
            || items.any(|item| binding.kind.takes(item))
    }
}

fn brings(import: &RustImport, kind: Kind) -> bool {
    match import.end {
        PathEnd::Module => kind.takes_modules(),
        PathEnd::Import | PathEnd::Name => true,
    }
}
