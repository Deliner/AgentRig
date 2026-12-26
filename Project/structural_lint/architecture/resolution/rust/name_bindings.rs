use super::name_query::{Binding, Choice, Located, Query, Wanted};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::{PathEnd, RustImport};
use anyhow::Result;

type Step<'a> = fn(&Rust<'a>, Binding<'_>, &mut Query<'_>) -> Result<Option<Located>>;

impl<'a> Rust<'a> {
    pub(super) fn bound(
        &self,
        binding: Binding<'_>,
        query: &mut Query<'_>,
    ) -> Result<Option<Located>> {
        let steps: [Step<'a>; 4] = [Self::submodule, Self::imported, Self::item, Self::brought];
        let mut choice = Choice::new(binding.end);
        for step in steps {
            choice.offer(step(self, binding, query)?);
            let settled = choice.settled();
            if settled {
                break;
            }
        }
        Ok(choice.found)
    }

    fn submodule(&self, binding: Binding<'_>, query: &mut Query<'_>) -> Result<Option<Located>> {
        let key = binding.key();
        let inside = query.inside(binding.module);
        let module = self.modules.get(&key);
        let visible = module.is_some_and(|module| inside || !module.private);
        Ok(visible.then_some(Located::Module(key)))
    }

    fn imported(&self, binding: Binding<'_>, query: &mut Query<'_>) -> Result<Option<Located>> {
        let module = binding.module;
        let key = binding.key();
        let import = self.imports.get(&key);
        let Some(import) = import.filter(|import| query.sees(module, import.access)) else {
            return Ok(None);
        };
        let wanted = Wanted {
            path: &import.path,
            end: match binding.end {
                PathEnd::Module => PathEnd::Module,
                PathEnd::Name => import.end,
            },
        };
        let alias = key.join("::");
        let imported = query.once(key, binding.end, |query| self.path(module, wanted, query));
        let Some(imported) = imported else {
            query.fail(format!("cyclic Rust import alias {alias}"));
            return Ok(None);
        };
        Ok(imported?.map(|imported| self.reexport(module, imported, query)))
    }

    fn item(&self, binding: Binding<'_>, query: &mut Query<'_>) -> Result<Option<Located>> {
        let items = self.items.get(&binding.key()).into_iter().flatten();
        let visible = items
            .filter(|item| query.sees(binding.module, item.access))
            .any(|item| binding.takes(item));
        Ok(visible.then(|| Located::Item(binding.module.to_vec())))
    }

    // DECISION: D136
    pub(super) fn brought(
        &self,
        binding: Binding<'_>,
        query: &mut Query<'_>,
    ) -> Result<Option<Located>> {
        let hidden = self.hides(binding);
        if hidden {
            return Ok(None);
        }
        let key = [binding.module, &["*".to_owned(), binding.name.to_owned()]].concat();
        let found = query.once(key, binding.end, |query| self.chosen(binding, query));
        found.unwrap_or(Ok(None))
    }

    // DECISION: D136
    fn chosen(&self, binding: Binding<'_>, query: &mut Query<'_>) -> Result<Option<Located>> {
        let mut choice = Choice::new(binding.end);
        for glob in self.visible_globs(binding.module, query) {
            choice.offer(self.through(glob, binding, query)?);
            let settled = choice.settled();
            if settled {
                break;
            }
        }
        Ok(choice.found)
    }

    fn hides(&self, binding: Binding<'_>) -> bool {
        let key = binding.key();
        match binding.end {
            PathEnd::Module => {
                let mut items = self.items.get(&key).into_iter().flatten();
                self.modules.contains_key(&key) || items.any(|item| item.is_type)
            }
            PathEnd::Name => false,
        }
    }

    fn through(
        &self,
        glob: &RustImport,
        binding: Binding<'_>,
        query: &mut Query<'_>,
    ) -> Result<Option<Located>> {
        let wanted = Wanted {
            path: &glob.path,
            end: PathEnd::Module,
        };
        let module = match self.path(binding.module, wanted, query)? {
            Some(Located::Module(module)) => module,
            Some(Located::Item(_) | Located::External(_)) | None => return Ok(None),
        };
        let brought = Binding {
            module: &module,
            ..binding
        };
        let found = query.within(binding.module, |query| self.bound(brought, query))?;
        Ok(found.map(|found| self.reexport(binding.module, found, query)))
    }

    // DECISION: D136
    pub(super) fn visible_globs(
        &self,
        module: &[String],
        query: &Query<'_>,
    ) -> Vec<&'a RustImport> {
        let globs = self.globs.get(module).into_iter().flatten().copied();
        globs
            .filter(|glob| query.sees(module, glob.access))
            .collect()
    }

    pub(super) fn binds(&self, binding: Binding<'_>) -> bool {
        let key = binding.key();
        let mut items = self.items.get(&key).into_iter().flatten();
        self.modules.contains_key(&key)
            || self.imports.contains_key(&key)
            || items.any(|item| binding.takes(item))
    }
}
