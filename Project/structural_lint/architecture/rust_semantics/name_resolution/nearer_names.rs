use super::{
    answer::{Answer, Sure},
    following::{Following, Openings, Told, around},
    import_line::ImportLine,
    module_lines::WrittenLines,
    outside_path::is_outside,
    question::Question,
    seen_name::{SeenName, Stand, Wanted, named},
    unseen_names::{leads_inside, scopes},
};
use hir_def::{
    ModuleDefId, ModuleId, expr_store::HygieneId, item_scope::ImportOrExternCrate,
    per_ns::Namespace, resolver::HasResolver,
};
use hir_expand::mod_path::{ModPath, PathKind};
use std::mem::take;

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
            let hiding = hiding.or_else(|| self.hiding_facade(stand, module, further));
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
            let given = given.filter(|given| !self.is_doubtful(stand, line, given));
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
            let gives = !stand.is_of_the_line(line) && self.brings(stand, line);
            let given = gives.then(|| self.behind(stand, line));
            let given = given.filter(|given| !given.is_missing());
            let is_given = given.is_some();
            if is_given {
                return given;
            }
        }
        None
    }

    fn hiding_facade(
        &mut self,
        stand: Stand<'_, '_>,
        module: ModuleId,
        further: &SeenName,
    ) -> Option<Answer> {
        let line = further.line.as_ref();
        let beside = line.is_some_and(|line| line.module() == module);
        if beside {
            return None;
        }
        let asked_again = !self.passed_over.is_empty();
        let closes = asked_again && self.closes_further(stand, module);
        let known = take(&mut self.lacking);
        let given = self.given_by_wildcards(stand, module);
        let hiding = match given {
            Some(given) => {
                let hides = closes || self.comes_through_a_text(stand, &given);
                hides.then_some(given)
            }
            None => closes.then(Answer::missing),
        };
        match hiding.is_some() {
            true => self.lacking.extend(known),
            false => self.lacking = known,
        }
        hiding
    }

    fn comes_through_a_text(&mut self, stand: Stand<'_, '_>, given: &Answer) -> bool {
        let mut used = given.lines.iter();
        used.any(|used| {
            let lines = self.lines.of(self.db, used.module);
            let mut texts = lines.all().filter(|line| line.is_in_a_text());
            let line = texts.find(|line| line.place() == used.line);
            line.is_some_and(|line| !line.begins_with_its_own(stand.wanted.name))
        })
    }

    pub(super) fn closes_its_wildcards(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> bool {
        let Wanted { name, space, .. } = stand.wanted;
        let made = self.lines.made(self.db, module).close(name, space);
        let lines = self.lines.of(self.db, module);
        let mut heard = lines
            .giving(name, space)
            .filter(|line| self.passed_over.contains(&line.place()));
        made || heard.any(|line| !line.is_wildcard()) || self.names_by_itself(stand, module)
    }

    fn names_by_itself(&self, stand: Stand<'_, '_>, module: ModuleId) -> bool {
        let Wanted { name, space, .. } = stand.wanted;
        let listed = module.def_map(self.db)[module].scope.get(name);
        let by_a_wildcard = |import: Option<ImportOrExternCrate>| match import {
            Some(ImportOrExternCrate::Glob(_)) => true,
            Some(ImportOrExternCrate::Import(_) | ImportOrExternCrate::ExternCrate(_)) | None => {
                false
            }
        };
        let import = match space {
            Namespace::Types => listed.types.map(|item| item.import),
            Namespace::Values => listed
                .values
                .map(|item| item.import.map(ImportOrExternCrate::from)),
            Namespace::Macros => listed.macros.map(|item| item.import),
        };
        import.is_some_and(|import| !by_a_wildcard(import))
    }

    pub(super) fn closes_beyond(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> bool {
        let Wanted { name, space, .. } = stand.wanted;
        let lines = self.lines.of(self.db, module);
        lines
            .giving(name, space)
            .any(|line| match self.passed_over.contains(&line.place()) {
                true => true,
                false => line.is_in_a_text() && self.brings(stand, line),
            })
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
        let passed = !self.passed_over.is_empty();
        let closed = passed && self.closes_its_wildcards(stand, module);
        let given = given.unwrap_or_else(|| match closed {
            true => Answer::missing(),
            false => stand.made_here(),
        });
        (!given.gives_way).then_some(given)
    }

    pub(super) fn is_doubtful(
        &mut self,
        stand: Stand<'_, '_>,
        line: &ImportLine,
        given: &Answer,
    ) -> bool {
        let supposed = match given.sure {
            Sure::Supposed => true,
            Sure::Own | Sure::Outside | Sure::Likely => false,
        };
        let goes_on = !line.is_wildcard() && !stand.wanted.rest.is_empty();
        supposed && goes_on && self.surely_gives(line, Namespace::Values)
    }

    pub(super) fn holds_the_name(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let goes_on = !line.is_wildcard() && !stand.wanted.rest.is_empty();
        match self.openings {
            Openings::AsListed => false,
            Openings::Followed => goes_on && self.surely_gives(line, Namespace::Types),
        }
    }

    pub(super) fn surely_gives(&mut self, line: &ImportLine, space: Namespace) -> bool {
        let question = Question {
            resolver: &line.module().resolver(self.db),
            path: line.path().clone(),
            space,
            hygiene: HygieneId::ROOT,
            line: Some(line.place()),
            last_writers: &[],
            judge: None,
        };
        let following = Following::new(self.db, line.module(), &mut *self.lines);
        match following.with_listed_openings().told(&question) {
            Told::Item(_) => true,
            Told::Nothing | Told::Unsurely => false,
        }
    }

    pub(super) fn is_hidden_behind(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let Some(module) = self.opened_by(line) else {
            return false;
        };
        let inside = Stand {
            module: Some(module),
            ..stand
        };
        let Some(seen) = inside.seen(self.db, self.lines) else {
            return false;
        };
        let mut readers = [stand.asking(), line.module()].into_iter();
        match readers.all(|reader| seen.is_open_to(self.db, reader)) {
            true => self.is_replaced(stand, line, &seen),
            false => seen.is_by_a_wildcard(),
        }
    }

    fn is_replaced(&mut self, stand: Stand<'_, '_>, line: &ImportLine, inner: &SeenName) -> bool {
        let here = Stand {
            module: Some(line.module()),
            ..stand
        };
        let here = here.seen(self.db, self.lines);
        here.is_none_or(|here| here.is_by_a_wildcard() && here.definition != inner.definition)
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
                let wins = nearer || line.is_wildcard();
                let asked = stand.is_of_the_line(text) || !text.is_open_to(self.db, stand.asking());
                wins && !asked && self.gives(stand, text)
            })
    }

    fn gives(&mut self, stand: Stand<'_, '_>, text: &ImportLine) -> bool {
        let unseen = !text.is_wildcard() && text.is_unresolved(self.db);
        unseen || self.brings(stand, text)
    }

    pub(super) fn brings(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let db = self.db;
        let Wanted { name, space, .. } = stand.wanted;
        let taker = line.module();
        let opens = line.is_wildcard() && line.is_in_a_text();
        let opened = opens.then(|| self.opened_by(line)).flatten();
        let given = match opened {
            Some(module) => {
                let path = ModPath::from_segments(PathKind::SELF, [name.clone()]);
                named(db, &module.resolver(db), &path, space)
            }
            None => named(db, &taker.resolver(db), &line.path_to(name, &[]), space),
        };
        given.is_some_and(|given| given.vis.is_visible_from(db, taker))
    }

    pub(super) fn is_lost_inside(
        &self,
        stand: Stand<'_, '_>,
        line: &ImportLine,
        first: &Answer,
    ) -> bool {
        let Wanted { name, rest, .. } = stand.wanted;
        let missing = first.is_missing() && !self.steps.is_in_a_circle();
        let goes_on = !rest.is_empty() && !stand.is_of_the_line(line);
        missing && goes_on && !line.begins_with_its_own(name)
    }

    pub(super) fn ends_inside(
        &mut self,
        stand: Stand<'_, '_>,
        line: &ImportLine,
        first: &Answer,
    ) -> bool {
        let lost = self.is_lost_inside(stand, line, first);
        let lines = lost.then(|| self.lines.of(self.db, line.module()));
        lines.is_some_and(|lines| {
            let givers = other_lines(stand, &lines).filter(|line| {
                let given = line.listed(self.db);
                let is_a_module = given.is_some_and(|given| self.is_an_own_module(given));
                is_a_module && self.hands_over(stand, line)
            });
            givers.count() == 1
        })
    }

    pub(super) fn opens_a_module(&self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let resolver = line.module().resolver(self.db);
        let path = line.path_to(stand.wanted.name, &[]);
        let given = named(self.db, &resolver, &path, Namespace::Types);
        given.is_some_and(|given| {
            let open = given.vis.is_visible_from(self.db, stand.asking());
            open && self.is_an_own_module(given.def)
        })
    }

    fn hands_over(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        match self.openings {
            Openings::AsListed => return true,
            Openings::Followed => {}
        }
        let question = Question {
            resolver: &line.module().resolver(self.db),
            path: line.path_to(stand.wanted.name, &[]),
            space: Namespace::Types,
            hygiene: HygieneId::ROOT,
            line: Some(line.place()),
            last_writers: &[],
            judge: None,
        };
        let following = Following::new(self.db, line.module(), &mut *self.lines);
        match following.with_listed_openings().told(&question) {
            Told::Nothing => false,
            Told::Unsurely | Told::Item(_) => true,
        }
    }

    fn is_an_own_module(&self, given: ModuleDefId) -> bool {
        match given {
            ModuleDefId::ModuleId(module) => !is_outside(self.db, module.krate(self.db)),
            ModuleDefId::FunctionId(_)
            | ModuleDefId::AdtId(_)
            | ModuleDefId::EnumVariantId(_)
            | ModuleDefId::ConstId(_)
            | ModuleDefId::StaticId(_)
            | ModuleDefId::TraitId(_)
            | ModuleDefId::TypeAliasId(_)
            | ModuleDefId::BuiltinType(_)
            | ModuleDefId::MacroId(_) => false,
        }
    }
}

pub(super) fn other_lines<'l>(
    stand: Stand<'l, 'l>,
    lines: &'l WrittenLines,
) -> impl Iterator<Item = &'l ImportLine> {
    let Wanted { name, space, .. } = stand.wanted;
    let named = lines.giving(name, space);
    named.filter(move |line| !line.is_wildcard() && !stand.is_of_the_line(line))
}
