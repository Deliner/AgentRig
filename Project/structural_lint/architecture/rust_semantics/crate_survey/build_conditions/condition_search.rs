use super::{
    choices::{Choice, Fit, State},
    condition_parts::{Condition, Given},
};
use cfg::{CfgAtom, CfgExpr};

const MOST_STEPS: usize = 4096;

pub(super) enum Met {
    Together,
    Never,
    Unknown,
}

#[derive(Clone, Copy)]
struct Wish<'c> {
    condition: &'c CfgExpr,
    state: State,
}

#[derive(Clone, Copy)]
struct Fork<'c> {
    ways: &'c [CfgExpr],
    state: State,
}

struct Search<'b> {
    build: &'b mut Choice,
    made: Vec<CfgAtom>,
    steps: usize,
}

pub(super) fn meet(given: &Given, build: &mut Choice) -> Met {
    let mut search = Search {
        build,
        made: Vec::new(),
        steps: MOST_STEPS,
    };
    let conditions = given.conditions().iter().map(Condition::expression);
    let state = State::On;
    let wishes = conditions.map(|condition| Wish { condition, state });
    let met = search.meets(wishes.collect(), Vec::new());
    match (met, search.steps) {
        (true, _) => Met::Together,
        (false, 0) => Met::Unknown,
        (false, _) => Met::Never,
    }
}

impl Search<'_> {
    fn meets<'c>(&mut self, open: Vec<Wish<'c>>, mut forks: Vec<Fork<'c>>) -> bool {
        let Some(steps) = self.steps.checked_sub(1) else {
            return false;
        };
        self.steps = steps;
        let before = self.made.len();
        let fails = !self.takes(open, &mut forks) || !self.meets_one_way(forks);
        if fails {
            for atom in self.made.drain(before..) {
                self.build.forget(&atom);
            }
        }
        !fails
    }

    fn takes<'c>(&mut self, mut open: Vec<Wish<'c>>, forks: &mut Vec<Fork<'c>>) -> bool {
        while let Some(Wish { condition, state }) = open.pop() {
            match (condition, state) {
                (CfgExpr::Invalid, _) => {}
                (CfgExpr::Atom(atom), _) => match self.build.take(atom, state) {
                    Fit::Known => {}
                    Fit::Fresh(atom) => self.made.push(atom),
                    Fit::Never => return false,
                },
                (CfgExpr::Not(condition), _) => {
                    let state = state.opposite();
                    open.push(Wish { condition, state });
                }
                (CfgExpr::All(parts), State::On) | (CfgExpr::Any(parts), State::Off) => {
                    open.extend(parts.iter().map(|condition| Wish { condition, state }));
                }
                (CfgExpr::All(ways), State::Off) | (CfgExpr::Any(ways), State::On) => {
                    forks.push(Fork { ways, state });
                }
            }
        }
        true
    }

    fn meets_one_way(&mut self, mut forks: Vec<Fork<'_>>) -> bool {
        let Some(Fork { ways, state }) = forks.pop() else {
            return true;
        };
        let mut ways = ways.iter();
        ways.any(|condition| self.meets(vec![Wish { condition, state }], forks.clone()))
    }
}
