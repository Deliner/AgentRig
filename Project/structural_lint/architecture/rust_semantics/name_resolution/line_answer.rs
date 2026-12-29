use super::{
    answer::{Answer, Found, Sure, UsedName, Way},
    following::{Following, stays_silent},
    import_line::ImportLine,
    outside_path::is_outside,
    question::Question,
    seen_name::{Stand, Wanted, named},
    steps::Step,
    unseen_names::{leads_inside, scopes},
};
use hir_def::{ModuleId, expr_store::HygieneId, resolver::HasResolver};
use hir_expand::mod_path::{ModPath, PathKind};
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
        let made = line.is_wildcard().then(|| self.made(stand, line));
        if let Some(made) = made.flatten() {
            return made;
        }
        let first = match stand.is_of_the_line(line) {
            true => Answer::missing(),
            false => self.behind(stand, line),
        };
        let settled = match (first.sure, line.is_wildcard()) {
            (Sure::Own, _) | (Sure::Outside, false) => true,
            (Sure::Outside, true) | (Sure::Likely | Sure::Supposed, _) => false,
        };
        if settled {
            return first;
        }
        self.best(stand, line, first)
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

    pub(super) fn hiding(&mut self, stand: Stand<'_, '_>) -> Option<Answer> {
        let db = self.db;
        let Wanted { name, space, .. } = stand.wanted;
        for module in scopes(db, stand.question.resolver.module()) {
            for line in self.lines.of(db, module).iter() {
                let written = !line.is_wildcard() && !line.is_in_a_text();
                let gives = written && line.may_give(name, space) && line.is_unresolved(db);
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
        let db = self.db;
        let start = stand.module.unwrap_or(stand.question.resolver.module());
        let around = scopes(db, start);
        let last = around.iter().position(|module| *module == line.module());
        let mut around = around.into_iter().take(last.unwrap_or(0) + 1);
        let name = stand.wanted.name;
        let module = around.find(|module| self.lines.made(db, *module).mention(name))?;
        let found = stand.module.map_or(Found::InPlace, Found::From);
        let given = self.given(stand, module);
        Some(given.unwrap_or_else(|| Answer {
            left: stand.left(),
            ..Answer::of(found, Sure::Supposed)
        }))
    }

    fn best(&mut self, stand: Stand<'_, '_>, line: &ImportLine, first: Answer) -> Answer {
        let outward = stand.module.is_none() && first.sure >= Sure::Likely;
        let in_a_circle = first.is_missing() && self.steps.is_in_a_circle();
        let beside = match in_a_circle && !line.is_wildcard() {
            true => Vec::new(),
            false => self.beside(stand, line),
        };
        let mut ways = Vec::from_iter(once(first).chain(beside));
        if outward {
            ways.extend(self.around(stand, line));
            let kind = PathKind::Abs;
            ways.push(self.follow(&Question {
                path: whole(kind, stand.wanted),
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
        let Wanted { name, space, .. } = stand.wanted;
        let module = line.module();
        let resolver = module.resolver(db);
        let mut answers = Vec::new();
        for other in self.lines.of(db, module).iter() {
            let another = other.is_wildcard() && other.place() != line.place();
            let brings = || named(db, &resolver, &other.path_to(name, &[]), space).is_some();
            let gives = another && other.is_open_to(db, asking) && brings();
            if gives {
                answers.push(self.behind(stand, other));
            }
        }
        answers
    }

    pub(super) fn given(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> Option<Answer> {
        let db = self.db;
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
            for line in self.lines.of(db, module).iter() {
                let inner = line.opened_module(db);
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

    fn given_in(&mut self, stand: Stand<'_, '_>, module: ModuleId) -> Option<Answer> {
        let db = self.db;
        let lines = self.lines.of(db, module);
        for line in lines.iter() {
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

    fn may_give(&self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let db = self.db;
        let Wanted { name, space, .. } = stand.wanted;
        let brings = || {
            let path = line.path_to(name, &[]);
            named(db, &line.module().resolver(db), &path, space).is_some()
        };
        let names = match line.is_wildcard() {
            true => line.is_in_a_text() && brings(),
            false => !stays_silent(stand.question) && line.may_give(name, space),
        };
        let asked = stand.is_of_the_line(line) || self.passed_over.contains(&line.place());
        names && !asked && line.is_open_to(db, stand.asking())
    }

    fn around(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> Option<Answer> {
        let outer = line.module().def_map(self.db).parent()?;
        Some(self.follow(&Question {
            resolver: &outer.resolver(self.db),
            path: whole(PathKind::Plain, stand.wanted),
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
            line: line.place(),
            space: stand.wanted.space,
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
        let unnamed = match self.answering(line) {
            Answering::OwnImport if whole => Some(names),
            Answering::Facade => Some(names),
            Answering::OwnWildcard if answer.lines.len() == 1 => Some(names + 1),
            Answering::OwnImport | Answering::OwnWildcard | Answering::Wildcard => None,
        };
        if let Some(unnamed) = unnamed {
            answer.named = answer.outside_length().saturating_sub(unnamed);
        }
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

fn whole(kind: PathKind, wanted: Wanted<'_>) -> ModPath {
    let names = [wanted.name].into_iter().chain(wanted.rest);
    ModPath::from_segments(kind, names.cloned())
}
