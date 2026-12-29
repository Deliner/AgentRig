use super::choices::{Choice, State};
use cfg::CfgExpr;

const MOST_STEPS: usize = 4096;

pub(super) enum Met {
    By(Choice),
    Never,
    Unknown,
}

struct Wish<'c> {
    condition: &'c CfgExpr,
    state: State,
}

#[derive(Clone)]
struct Fork<'c> {
    ways: &'c [CfgExpr],
    state: State,
}

struct Search {
    steps: usize,
}

pub(super) fn met(condition: &CfgExpr, choice: &Choice) -> Met {
    let mut search = Search { steps: MOST_STEPS };
    let state = State::On;
    let found = search.solved(choice.clone(), vec![Wish { condition, state }], Vec::new());
    match (found, search.steps) {
        (Some(choice), _) => Met::By(choice),
        (None, 0) => Met::Unknown,
        (None, _) => Met::Never,
    }
}

impl Search {
    fn solved<'c>(
        &mut self,
        mut choice: Choice,
        mut open: Vec<Wish<'c>>,
        mut forks: Vec<Fork<'c>>,
    ) -> Option<Choice> {
        self.steps = self.steps.checked_sub(1)?;
        while let Some(Wish { condition, state }) = open.pop() {
            match (condition, state) {
                (CfgExpr::Invalid, _) => {}
                (CfgExpr::Atom(atom), _) => choice = choice.with(atom, state)?,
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
        let Some(Fork { ways, state }) = forks.pop() else {
            return Some(choice);
        };
        ways.iter().find_map(|condition| {
            let way = vec![Wish { condition, state }];
            self.solved(choice.clone(), way, forks.clone())
        })
    }
}
