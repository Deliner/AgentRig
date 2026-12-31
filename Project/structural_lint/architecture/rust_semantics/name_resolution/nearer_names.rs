use super::{
    answer::Answer,
    following::{Following, around},
    import_line::ImportLine,
    seen_name::{SeenName, Stand, Wanted, named},
    unseen_names::{leads_inside, scopes},
};
use hir_def::{
    ModuleId, item_scope::ImportOrExternCrate, per_ns::Namespace, resolver::HasResolver,
};

impl Following<'_, '_> {
    pub(super) fn up_to(&self, stand: Stand<'_, '_>, last: ModuleId) -> Vec<ModuleId> {
        let mut around = scopes(self.db, stand.start());
        let last = around.iter().position(|module| *module == last);
        around.truncate(last.unwrap_or(0) + 1);
        around
    }

    fn nearer(&self, stand: Stand<'_, '_>, further: &SeenName) -> Vec<ModuleId> {
        let db = self.db;
        match &further.line {
            _ if stand.surely_names_a_crate() => Vec::new(),
            Some(line) if line.is_wildcard() => self.up_to(stand, line.module()),
            Some(line) => self.before(stand, line.module()),
            None if stand.names_a_prelude(db, further.definition) => self.before_a_crate(stand),
            None => match around(db, further.definition) {
                Some(module) => self.before(stand, module),
                None => self.before_a_crate(stand),
            },
        }
    }

    fn before(&self, stand: Stand<'_, '_>, last: ModuleId) -> Vec<ModuleId> {
        let mut around = self.up_to(stand, last);
        around.pop();
        around
    }

    fn before_a_crate(&self, stand: Stand<'_, '_>) -> Vec<ModuleId> {
        let db = self.db;
        let is_named_here = |module: ModuleId| {
            let named = module.def_map(db)[module].scope.get(stand.wanted.name);
            let import = named.types.and_then(|item| item.import);
            import.is_some_and(|import| match import {
                ImportOrExternCrate::ExternCrate(_) => true,
                ImportOrExternCrate::Glob(_) | ImportOrExternCrate::Import(_) => false,
            })
        };
        let around = scopes(db, stand.start()).into_iter();
        around
            .take_while(|module| !is_named_here(*module))
            .collect()
    }

    pub(super) fn hiding(&mut self, stand: Stand<'_, '_>, further: &SeenName) -> Option<Answer> {
        for module in self.nearer(stand, further) {
            let written = self.hiding_line(stand, module);
            let written = written.or_else(|| self.hiding_wildcard(stand, module));
            let hiding = written.or_else(|| match further.line {
                Some(_) => None,
                None => self.hiding_text(stand, module),
            });
            let is_hidden = hiding.is_some();
            if is_hidden {
                return hiding;
            }
        }
        None
    }

    fn hiding_line(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> Option<Answer> {
        let Wanted { name, space, .. } = stand.wanted;
        for line in self.lines.of(self.db, module).giving(name, space) {
            let written = !line.is_wildcard() && !line.is_in_a_text();
            let hides = written && !stand.is_of_the_line(line) && self.leads_unseen(stand, line);
            let given = hides.then(|| self.behind(stand, line));
            let given = given.filter(|given| !given.is_missing());
            let is_given = given.is_some();
            if is_given {
                return given;
            }
        }
        None
    }

    fn hiding_wildcard(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> Option<Answer> {
        let db = self.db;
        let Wanted { name, space, .. } = stand.wanted;
        let listed = module.def_map(db)[module].scope.get(name);
        let is_listed = match space {
            Namespace::Types => listed.types.is_some(),
            Namespace::Values => listed.values.is_some(),
            Namespace::Macros => listed.macros.is_some(),
        };
        let may_be_overlooked = module.is_block_module(db) && !is_listed;
        let lines = may_be_overlooked.then(|| self.lines.of(db, module))?;
        for line in lines.wildcards().filter(|line| !line.is_in_a_text()) {
            let gives = !stand.is_of_the_line(line) && self.brings_open(stand, line);
            let given = gives.then(|| self.behind(stand, line));
            let given = given.filter(|given| !given.is_missing());
            let is_given = given.is_some();
            if is_given {
                return given;
            }
        }
        None
    }

    pub(super) fn closes_further(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> bool {
        let Wanted { name, space, .. } = stand.wanted;
        let lines = self.lines.of(self.db, module);
        let mut heard = lines
            .giving(name, space)
            .filter(|line| self.passed_over.contains(&line.place()));
        heard.any(|line| !line.is_wildcard() || self.brings(stand, line))
    }

    fn hiding_text(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> Option<Answer> {
        let Wanted { name, space, .. } = stand.wanted;
        let made = self.lines.made(self.db, module).close(name, space);
        let lines = self.lines.of(self.db, module);
        let mut texts = lines.giving(name, space).filter(|line| line.is_in_a_text());
        let hides = made
            || texts.any(|text| {
                let gives = self.brings(stand, text) || self.leads_unseen(stand, text);
                gives && !stand.is_of_the_line(text)
            });
        let given = hides.then(|| self.given(stand, module))?;
        Some(given.unwrap_or_else(|| stand.made_here()))
    }

    fn leads_unseen(&self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let unseen = !line.is_wildcard() && line.is_unresolved(self.db);
        unseen && leads_inside(self.db, line, stand.wanted.name)
    }

    pub(super) fn made(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> Option<Answer> {
        let mut around = self.up_to(stand, line.module()).into_iter();
        let module = around.find(|module| self.is_hidden_in(stand, line, *module))?;
        let given = self.given(stand, module);
        Some(given.unwrap_or_else(|| stand.made_here()))
    }

    fn is_hidden_in(&mut self, stand: Stand<'_, '_>, line: &ImportLine, module: ModuleId) -> bool {
        let Wanted { name, rest, space } = stand.wanted;
        let nearer = module != line.module();
        let made = self.lines.made(self.db, module);
        let by_an_item = match line.is_wildcard() {
            true => made.hide(name, rest, space),
            false => nearer && made.close(name, space),
        };
        let lines = self.lines.of(self.db, module);
        let mut texts = lines.giving(name, space).filter(|line| line.is_in_a_text());
        by_an_item
            || texts.any(|text| {
                let wins = match text.is_wildcard() {
                    true => nearer && self.brings(stand, text),
                    false => nearer || line.is_wildcard(),
                };
                wins && !stand.is_of_the_line(text)
            })
    }

    fn brings_open(&self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let Wanted { name, space, .. } = stand.wanted;
        let taker = line.module();
        let given = named(
            self.db,
            &taker.resolver(self.db),
            &line.path_to(name, &[]),
            space,
        );
        given.is_some_and(|given| given.vis.is_visible_from(self.db, taker))
    }

    pub(super) fn brings(&self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let Wanted { name, space, .. } = stand.wanted;
        let resolver = line.module().resolver(self.db);
        named(self.db, &resolver, &line.path_to(name, &[]), space).is_some()
    }
}
