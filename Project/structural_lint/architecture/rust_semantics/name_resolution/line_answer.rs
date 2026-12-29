use super::{
    answer::{Answer, Found, Sure, UsedName},
    following::Following,
    hidden_names::mentioned,
    import_line::ImportLine,
    question::Question,
    seen_name::{Stand, Wanted, named},
    steps::Step,
    unseen_names::scopes,
};
use hir_def::{ModuleId, expr_store::HygieneId, resolver::HasResolver};
use hir_expand::mod_path::{ModPath, PathKind};
use std::iter::once;

enum Answering {
    OwnImport,
    Facade,
    OwnWildcard,
    Wildcard,
}

impl Following<'_, '_> {
    pub(super) fn through(&mut self, stand: Stand<'_, '_>, line: &ImportLine) -> Answer {
        let hidden = line.is_wildcard() && self.may_be_made(stand, line);
        if hidden {
            let found = stand.module.map_or(Found::InPlace, Found::From);
            return Answer {
                left: stand.left(),
                ..Answer::of(found, Sure::Supposed)
            };
        }
        let itself = stand.question.line == Some(line.place());
        let first = if itself {
            Answer::missing()
        } else {
            self.behind(stand, line)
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
        let best = self.best(stand, closed, Answer::missing());
        Answer {
            sure: Sure::Supposed,
            ..best
        }
    }

    fn may_be_made(&self, stand: Stand<'_, '_>, line: &ImportLine) -> bool {
        let db = self.db;
        let start = stand.module.unwrap_or(stand.question.resolver.module());
        let around = scopes(db, start);
        let last = around.iter().position(|module| *module == line.module());
        let mut around = around.into_iter().take(last.unwrap_or(0) + 1);
        around.any(|module| mentioned(db, module, stand.wanted.name))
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
        let asking = stand.asking();
        let lines = self.lines.of(db, module);
        let lines = lines.iter().filter(|line| {
            let names = !line.is_wildcard() && line.may_give(stand.wanted.name);
            let itself = stand.question.line == Some(line.place());
            names && !itself && line.is_open_to(db, asking)
        });
        let mut answers = lines.map(|line| self.behind(stand, line));
        answers.find(|answer| !answer.is_missing())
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
        let writers = stand.question.writers(self.db, rest.len());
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
