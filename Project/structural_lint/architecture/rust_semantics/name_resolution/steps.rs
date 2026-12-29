use super::{answer::Answer, import_line::LinePlace};
use hir_def::{ModuleId, per_ns::Namespace};
use hir_expand::name::Name;
use std::collections::HashMap;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Step {
    pub line: LinePlace,
    pub named_in: Option<ModuleId>,
    pub name: Name,
    pub taken: Namespace,
    pub rest: Vec<Name>,
    pub asking: Vec<ModuleId>,
    pub space: Namespace,
}

impl Step {
    fn repeats(&self, earlier: &Self, since: &[Self]) -> bool {
        let meets = self.returns_to(earlier) || self.rivals(earlier);
        let same_name = self.name == earlier.name && self.rest.ends_with(&earlier.rest);
        let kept = since.iter().all(|step| step.keeps(&earlier.rest));
        let endless = kept || self.rest == earlier.rest;
        meets && same_name && endless
    }

    fn keeps(&self, rest: &[Name]) -> bool {
        self.rest.len() >= rest.len()
    }

    fn returns_to(&self, earlier: &Self) -> bool {
        let same_kind = self.space == earlier.space && self.taken == earlier.taken;
        self.line == earlier.line && same_kind
    }

    fn rivals(&self, earlier: &Self) -> bool {
        let one_place = self.named_in == earlier.named_in && self.taken == earlier.taken;
        one_place && self.named_in.is_some()
    }
}

#[derive(Clone)]
struct Partial {
    answer: Answer,
    waits_for: usize,
}

#[derive(Default)]
pub(super) struct Steps {
    known: HashMap<Step, Answer>,
    partial: HashMap<Step, Partial>,
    open: Vec<Step>,
    circle: Option<usize>,
}

impl Steps {
    pub fn is_in_a_circle(&self) -> bool {
        self.circle.is_some()
    }

    pub fn come_back_to(&self, module: ModuleId, name: &Name, taken: Namespace) -> bool {
        let asks = self.open.iter().any(|step| {
            let here = step.named_in == Some(module) && step.taken == taken;
            here && step.name == *name
        });
        asks && self.is_in_a_circle()
    }

    pub fn told(&mut self, step: &Step) -> Option<Answer> {
        if let Some(known) = self.known.get(step) {
            return Some(known.clone());
        }
        let partial = self.partial.get(step).cloned();
        let Partial { answer, waits_for } = partial.or_else(|| self.returned(step))?;
        self.circle = self.circle.into_iter().chain([waits_for]).min();
        Some(answer)
    }

    fn returned(&self, step: &Step) -> Option<Partial> {
        let mut earlier = self.open.iter().enumerate();
        let (waits_for, _) = earlier.find(|(at, open)| step.repeats(open, &self.open[at + 1..]))?;
        Some(Partial {
            answer: Answer::missing(),
            waits_for,
        })
    }

    pub fn enter(&mut self, step: Step) {
        self.open.push(step);
    }

    pub fn leave(&mut self, answer: &Answer) {
        let Some(step) = self.open.pop() else {
            return;
        };
        let answer = answer.clone();
        match self.circle.filter(|circle| *circle < self.open.len()) {
            Some(waits_for) => {
                self.partial.insert(step, Partial { answer, waits_for });
            }
            None => {
                self.circle = None;
                self.partial.clear();
                self.known.insert(step, answer);
            }
        }
    }
}
