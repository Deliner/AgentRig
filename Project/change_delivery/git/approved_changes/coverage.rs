use super::content::{Change, Content};
use super::replay::replay;
use crate::system_access::vcs::Repository;
use anyhow::Result;

pub(super) struct History {
    pub granted: Vec<Change>,
    pub introduced: Vec<Change>,
}
pub(super) struct Step {
    pub change: Change,
    pub covered: bool,
}
pub(super) struct Coverage {
    pub steps: Vec<Step>,
    pub remaining: Vec<Change>,
}
impl Coverage {
    pub fn of(repository: &Repository<'_>, history: History) -> Result<Self> {
        let mut remaining = history.granted;
        let mut steps = Vec::new();
        for change in history.introduced {
            let same = remaining.iter().position(|own| own.after == change.after);
            let covered = spend(&mut remaining, same);
            steps.push(Step { change, covered });
        }
        for step in steps.iter_mut().filter(|step| !step.covered) {
            let replayed = replayed(repository, &remaining, &step.change)?;
            step.covered = spend(&mut remaining, replayed);
        }
        Ok(Self { steps, remaining })
    }
    pub fn holds(&self, content: &Content) -> bool {
        self.remaining.iter().any(|own| own.after == *content)
    }
    pub fn uncovered(&self, content: &Content) -> usize {
        let uncovered = self.steps.iter().filter(|step| !step.covered);
        uncovered
            .filter(|step| step.change.after == *content)
            .count()
    }
    pub fn reaches(&self, content: &Content) -> bool {
        let introduced = self.steps.iter().any(|step| step.change.after == *content);
        let granted = introduced || self.holds(content);
        granted && self.uncovered(content) == 0
    }
}

fn spend(remaining: &mut Vec<Change>, position: Option<usize>) -> bool {
    let Some(position) = position else {
        return false;
    };
    remaining.remove(position);
    true
}

fn replayed(
    repository: &Repository<'_>,
    granted: &[Change],
    introduced: &Change,
) -> Result<Option<usize>> {
    for (position, own) in granted.iter().enumerate() {
        let result = replay(repository, &introduced.before, own)?;
        let same = result.as_ref() == Some(&introduced.after);
        if same {
            return Ok(Some(position));
        }
    }
    Ok(None)
}
