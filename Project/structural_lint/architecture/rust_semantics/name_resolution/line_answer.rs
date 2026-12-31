use super::{
    answer::{Answer, Found, Sure, UsedName, Way},
    following::{Following, Openings, stays_silent},
    import_line::ImportLine,
    module_lines::{Opening, Unheard, WrittenLines},
    outside_path::{certainty, is_outside, named_by},
    question::Question,
    seen_name::{SeenName, Stand, Wanted, named},
    steps::Step,
    unseen_names::{leads_inside, scopes},
};
use crate::structural_lint::architecture::rust_semantics::crate_database::STANDARD;
use hir_def::{
    ModuleDefId, ModuleId, expr_store::HygieneId, per_ns::Namespace, resolver::HasResolver,
};
use hir_expand::mod_path::PathKind;
use std::iter::once;

#[derive(Clone, Copy)]
struct Opened {
    module: ModuleId,
    giver: ModuleId,
}

enum Answering {
    OwnImport,
    Facade,
    OwnWildcard,
    Wildcard,
}

impl Following<'_, '_> {
    pub(super) fn through(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> Answer {
        if let Some(made) = self.made(stand, line) {
            return made;
        }
        let lines = self.lines.of(self.db, line.module());
        let another = stand.is_of_the_line(line).then(|| {
            let mut others = other_lines(stand, &lines);
            others.find(|other| !other.begins_with_its_own(stand.wanted.name))
        });
        let line = another.flatten().unwrap_or(line);
        let first = match stand.is_of_the_line(line) {
            true => Answer::missing(),
            false => self.behind(stand, line),
        };
        let settled = match (first.sure, line.is_wildcard()) {
            (Sure::Own, _) | (Sure::Outside, false) => true,
            (Sure::Outside | Sure::Likely | Sure::Supposed, true) => false,
            (Sure::Likely | Sure::Supposed, false) => {
                begins_elsewhere(stand, &first) || self.ends_inside(stand, line, &first)
            }
        };
        if settled {
            return first;
        }
        self.best(stand, line, first)
    }

    fn ends_inside(&mut self, stand: Stand<'_, '_>, line: &ImportLine, first: &Answer) -> bool {
        let Wanted { name, rest, .. } = stand.wanted;
        let missing = first.is_missing() && !self.steps.is_in_a_circle();
        let goes_on = !rest.is_empty() && !stand.is_of_the_line(line);
        let ends = missing && goes_on && !line.begins_with_its_own(name);
        let lines = ends.then(|| self.lines.of(self.db, line.module()));
        lines.is_some_and(|lines| {
            let givers = other_lines(stand, &lines);
            givers.filter(|line| self.gives_a_module(line)).count() == 1
        })
    }

    fn gives_a_module(&self, line: &ImportLine) -> bool {
        line.listed(self.db).is_some_and(|given| match given {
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
        })
    }

    pub(super) fn past(&mut self, stand: Stand<'_, '_>, closed: &ImportLine) -> Answer {
        let asks = closed.is_wildcard() && !stand.is_of_the_line(closed);
        let followed = asks && closed.is_open_to(self.db, stand.asking());
        if followed {
            let behind = self.behind(stand, closed);
            let certain = !behind.is_missing() && behind.sure < Sure::Likely;
            if certain {
                return behind;
            }
        }
        let best = self.best(stand, closed, Answer::missing());
        Answer {
            sure: Sure::Supposed,
            ..best
        }
    }

    pub(super) fn up_to(&self, stand: Stand<'_, '_>, last: ModuleId) -> Vec<ModuleId> {
        let mut around = scopes(self.db, stand.start());
        let last = around.iter().position(|module| *module == last);
        around.truncate(last.unwrap_or(0) + 1);
        around
    }

    pub(super) fn before(&self, stand: Stand<'_, '_>, last: ModuleId) -> Vec<ModuleId> {
        let mut around = self.up_to(stand, last);
        around.pop();
        around
    }

    pub(super) fn hiding(&mut self, stand: Stand<'_, '_>, nearer: Vec<ModuleId>) -> Option<Answer> {
        let db = self.db;
        let Wanted { name, space, .. } = stand.wanted;
        for module in nearer {
            for line in self.lines.of(db, module).giving(name, space) {
                let written = !line.is_wildcard() && !line.is_in_a_text();
                let gives = written && line.is_unresolved(db);
                let asked = gives && !stand.is_of_the_line(line);
                let hides = asked && leads_inside(db, line, name);
                let given = hides.then(|| self.behind(stand, line));
                if let Some(given) = given.filter(|given| !given.is_missing()) {
                    return Some(given);
                }
            }
        }
        None
    }

    fn made(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> Option<Answer> {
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

    fn brings(&self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let Wanted { name, space, .. } = stand.wanted;
        let resolver = line.module().resolver(self.db);
        named(self.db, &resolver, &line.path_to(name, &[]), space).is_some()
    }

    fn is_asked(&self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        stand.is_of_the_line(line) || self.passed_over.contains(&line.place())
    }

    fn best(&mut self, stand: Stand<'_, '_>, line: &ImportLine, first: Answer) -> Answer {
        let outward = stand.module.is_none() && first.sure >= Sure::Likely;
        let Wanted { name, space, .. } = stand.wanted;
        let asked_again = self.steps.come_back_to(line.module(), name, space);
        let goes_back = first.is_missing() && !line.is_wildcard() && asked_again;
        let beside = match goes_back {
            true => Vec::new(),
            false => self.beside(stand, line),
        };
        let mut ways = Vec::from_iter(once(first).chain(beside));
        if outward {
            ways.extend(self.around(stand, line));
            let kind = PathKind::Abs;
            ways.push(self.follow(&Question {
                path: stand.wanted.path(kind),
                ..*stand.question
            }));
        }
        ways.retain(|way| !way.is_missing());
        let Some(mut best) = ways.iter().min_by_key(|way| way.sure).cloned() else {
            return self.missing(stand);
        };
        let same = ways.into_iter();
        let same = same.filter(|way| way.sure == best.sure && way.outside == best.outside);
        best.named = same.map(|way| way.named).min().unwrap_or(best.named);
        best
    }

    fn beside(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> Vec<Answer> {
        let db = self.db;
        let asking = stand.asking();
        let module = line.module();
        let mut answers = Vec::new();
        for other in self.lines.of(db, module).wildcards() {
            let another = other.place() != line.place();
            let gives = another && other.is_open_to(db, asking) && self.brings(stand, other);
            if gives {
                answers.push(self.behind(stand, other));
            }
        }
        answers
    }

    pub(super) fn given(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> Option<Answer> {
        let db = self.db;
        let silent = self.is_silent(stand, module);
        if silent {
            return None;
        }
        let giver = stand.module.unwrap_or(module);
        let mut opened = vec![Opened { module, giver }];
        let mut at = 0;
        while let Some(Opened { module, giver }) = opened.get(at).copied() {
            let of_the_giver = Stand {
                module: Some(giver),
                ..stand
            };
            if let Some(given) = self.given_in(of_the_giver, module) {
                return Some(given);
            }
            let Wanted { name, space, .. } = stand.wanted;
            let closed = self.lines.made(db, module).close(name, space);
            if closed {
                return Some(stand.made_here());
            }
            for line in self.lines.of(db, module).wildcards() {
                let inner = self.opened_by(line);
                let inner = inner.filter(|inner| !is_outside(db, inner.krate(db)));
                let known = |inner| opened.iter().any(|opened| opened.module == inner);
                let fresh = inner.filter(|inner| !known(*inner));
                let fresh = fresh.filter(|_| line.is_open_to(db, stand.asking()));
                opened.extend(fresh.map(|module| Opened {
                    module,
                    giver: match self.is_own(giver) {
                        true => module,
                        false => giver,
                    },
                }));
            }
            at += 1;
        }
        None
    }

    fn is_silent(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> bool {
        match self.openings {
            Openings::AsListed => return false,
            Openings::Followed => {}
        }
        let Wanted { name, space, .. } = stand.wanted;
        let unheard = |module| Unheard {
            module,
            name: name.clone(),
            space,
        };
        if let Some(known) = self.lines.silent.get(&unheard(module)) {
            return *known;
        }
        let mut around = vec![module];
        let mut at = 0;
        while let Some(next) = around.get(at).copied() {
            at += 1;
            let known = self.lines.silent.get(&unheard(next)) == Some(&true);
            if known {
                continue;
            }
            let Some(opened) = self.opened_in_silence(stand, next) else {
                self.lines.silent.insert(unheard(module), false);
                return false;
            };
            let fresh = opened.into_iter().filter(|inner| !around.contains(inner));
            let fresh = Vec::from_iter(fresh);
            around.extend(fresh);
        }
        let silent = around.into_iter().map(|module| (unheard(module), true));
        self.lines.silent.extend(silent);
        true
    }

    fn opened_in_silence(
        &mut self,
        stand: Stand<'_, '_>,
        module: ModuleId,
    ) -> Option<Vec<ModuleId>> {
        let db = self.db;
        let Wanted { name, space, .. } = stand.wanted;
        let closed = self.lines.made(db, module).close(name, space);
        if closed {
            return None;
        }
        let mut opened = Vec::new();
        for line in self.lines.of(db, module).giving(name, space) {
            let may_speak = !line.is_wildcard() || line.is_in_a_text();
            if may_speak {
                return None;
            }
            let Some(inner) = self.opened_by(line) else {
                continue;
            };
            let inside = Stand {
                module: Some(inner),
                ..stand
            };
            let speaks = inside.seen(db, self.lines).is_some();
            if speaks {
                return None;
            }
            let own = !is_outside(db, inner.krate(db));
            opened.extend(own.then_some(inner));
        }
        Some(opened)
    }

    fn given_in(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> Option<Answer> {
        let db = self.db;
        let Wanted { name, space, .. } = stand.wanted;
        for line in self.lines.of(db, module).giving(name, space) {
            let asked = self.may_give(stand, line);
            let answer = asked.then(|| self.behind(stand, line));
            let answer = answer.filter(|answer| !answer.is_missing());
            let has_rivals = answer.is_some() && line.is_in_a_text();
            if has_rivals {
                self.heard.push(line.place());
            }
            if let Some(answer) = answer {
                return Some(answer);
            }
        }
        None
    }

    fn may_give(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let names = match line.is_wildcard() {
            true if line.is_in_a_text() => self.brings(stand, line),
            true => self.is_hidden_behind(stand, line),
            false => !stays_silent(stand.question) && self.hands_on(stand, line),
        };
        names && !self.is_asked(stand, line) && line.is_open_to(self.db, stand.asking())
    }

    fn is_hidden_behind(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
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

    pub fn opened_by(&mut self, line: &ImportLine) -> Option<ModuleId> {
        let db = self.db;
        let opening = Opening {
            module: line.module(),
            line: line.place(),
        };
        if let Some(known) = self.lines.opened.get(&opening) {
            return *known;
        }
        let listed = line.listed(db);
        let own = listed.is_none_or(|listed| certainty(db, listed) < Sure::Outside);
        let opened = match (&self.openings, own) {
            (Openings::Followed, true) => {
                let question = Question {
                    resolver: &line.module().resolver(db),
                    path: line.path().clone(),
                    space: Namespace::Types,
                    hygiene: HygieneId::ROOT,
                    line: Some(line.place()),
                    last_writers: &[],
                };
                let following = Following::new(db, line.module(), &mut *self.lines);
                let following = following.with_listed_openings();
                following.definition(&question).or(listed)
            }
            (Openings::AsListed, _) | (Openings::Followed, false) => return module_in(listed),
        };
        let opened = module_in(opened);
        self.lines.opened.insert(opening, opened);
        opened
    }

    fn hands_on(&self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        match stand.wanted.space {
            Namespace::Types => line.is_declared_open_to(self.db, stand.asking()),
            Namespace::Values | Namespace::Macros => true,
        }
    }

    fn around(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> Option<Answer> {
        let outer = line.module().def_map(self.db).parent()?;
        Some(self.follow(&Question {
            resolver: &outer.resolver(self.db),
            path: stand.wanted.path(PathKind::Plain),
            ..*stand.question
        }))
    }

    fn behind(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> Answer {
        let Wanted {
            name,
            rest,
            space: taken,
        } = stand.wanted;
        let own_name = usize::from(line.is_wildcard());
        let writers = stand.question.writers(self.db, rest.len() + own_name);
        let step = Step {
            line: line.place(),
            named_in: (!line.is_wildcard()).then_some(line.module()),
            name: name.clone(),
            taken,
            rest: rest.to_vec(),
            asking: writers.clone(),
            space: stand.question.space,
        };
        if let Some(told) = self.steps.told(&step) {
            return told;
        }
        self.steps.enter(step);
        let mut answer = self.follow(&Question {
            resolver: &line.module().resolver(self.db),
            path: line.path_to(name, rest),
            space: stand.question.space,
            hygiene: HygieneId::ROOT,
            line: Some(line.place()),
            last_writers: &writers,
        });
        let answered = !answer.is_missing();
        if answered {
            self.judged(stand, line, &mut answer);
        }
        self.steps.leave(&answer);
        answer
    }

    fn judged(&self, stand: Stand<'_, '_>, line: &ImportLine, answer: &mut Answer) {
        let used = UsedName {
            module: line.module(),
            line: line.place(),
            space: stand.wanted.space,
            names_behind: stand.wanted.rest.len(),
        };
        answer.lines.retain(|line| *line != used);
        answer.lines.push(used);
        answer.way = match self.answering(line) {
            Answering::OwnWildcard => Way::Wildcard,
            Answering::OwnImport | Answering::Facade | Answering::Wildcard => Way::Name,
        };
        let names = stand.wanted.rest.len();
        let taken_here = answer.left.is_some_and(|left| left >= names);
        if taken_here {
            answer.left = Some(names);
        }
        let whole = names == 0;
        let named = match self.answering(line) {
            Answering::OwnImport if whole => answer.outside_length(),
            Answering::Facade => answer.outside_length().saturating_sub(names),
            Answering::OwnWildcard if answer.lines.len() == 1 => {
                named_by(self.db, line, answer, names + 1)
            }
            Answering::OwnImport | Answering::OwnWildcard | Answering::Wildcard => answer.named,
        };
        answer.named = named;
        let elsewhere = stand.module.filter(|module| !self.is_own(*module));
        let counts_here = taken_here;
        if let (Some(module), true) = (elsewhere, counts_here) {
            answer.found = Found::From(module);
        }
    }

    fn answering(&self, line: &ImportLine) -> Answering {
        match (line.is_wildcard(), self.is_own(line.module())) {
            (true, true) => Answering::OwnWildcard,
            (true, false) => Answering::Wildcard,
            (false, true) => Answering::OwnImport,
            (false, false) => Answering::Facade,
        }
    }
}

fn other_lines<'l>(
    stand: Stand<'l, 'l>,
    lines: &'l WrittenLines,
) -> impl Iterator<Item = &'l ImportLine> {
    let Wanted { name, space, .. } = stand.wanted;
    let named = lines.giving(name, space);
    named.filter(move |line| !line.is_wildcard() && !stand.is_of_the_line(line))
}

fn module_in(named: Option<ModuleDefId>) -> Option<ModuleId> {
    let ModuleDefId::ModuleId(module) = named? else {
        return None;
    };
    Some(module)
}

fn begins_elsewhere(stand: Stand<'_, '_>, first: &Answer) -> bool {
    let mut owners = first.outside.iter().filter_map(|path| path.first());
    let of_a_crate = owners.any(|owner| owner != STANDARD);
    of_a_crate && !stand.wanted.rest.is_empty()
}
