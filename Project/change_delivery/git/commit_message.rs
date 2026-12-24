use super::state::State;
use crate::project_memory::{carried_card, unnamed_cancellations};
use crate::settings_model::project_model::Context;
use crate::system_access::vcs::{Repository, Revisions};
use anyhow::Result;

const LONGEST: usize = 100;

pub(super) struct Update<'a> {
    pub branch: &'a str,
    pub old: &'a str,
    pub new: &'a str,
}

impl Update<'_> {
    pub(super) fn faults(
        &self,
        context: &Context,
        repository: &Repository<'_>,
    ) -> Result<Vec<String>> {
        let Some(card) = carried_card(context, self.branch) else {
            return Ok(Vec::new());
        };
        let Some(parent) = self.committed_on(repository)? else {
            return Ok(Vec::new());
        };
        let commit = Revisions {
            from: &parent,
            to: self.new,
        };
        let printed = ["show", "-s", "--no-show-signature", "--format=%B", self.new];
        let message = repository.run(&printed)?;
        let message = String::from_utf8_lossy(&message);
        let subject = message.lines().next().unwrap_or_default();
        let reset = State::of(context)?.reset_by(repository, commit, subject)?;
        if reset {
            return Ok(Vec::new());
        }
        let unnamed = unnamed_cancellations(context, repository, commit, &message)?;
        let text = subject.strip_prefix(&format!("{card}: "));
        let misnamed = text.is_none_or(|text| text.trim().is_empty());
        let faults = [
            misnamed.then(|| {
                format!(
                    "a commit on {} is named `{card}: what it changes`, not `{subject}`",
                    self.branch
                )
            }),
            overlong(subject),
            silent(&unnamed),
        ];
        Ok(faults.into_iter().flatten().collect())
    }

    fn committed_on(&self, repository: &Repository<'_>) -> Result<Option<String>> {
        let still = self.old == self.new || unset(self.old) || unset(self.new);
        if still {
            return Ok(None);
        }
        let parents = repository.parents(self.new)?;
        let [parent] = parents.as_slice() else {
            return Ok(None);
        };
        let added = parent == self.old || repository.parents(self.old)? == parents;
        Ok(added.then(|| parent.clone()))
    }
}

pub(super) fn unset(revision: &str) -> bool {
    revision.chars().all(|digit| digit == '0')
}

fn overlong(subject: &str) -> Option<String> {
    let length = subject.chars().count();
    let long = length > LONGEST;
    long.then(|| {
        format!(
            "the first line of the message has {length} characters with the card number; the limit is {LONGEST}"
        )
    })
}

fn silent(unnamed: &[String]) -> Option<String> {
    let cancels = !unnamed.is_empty();
    cancels.then(|| {
        format!(
            "the commit cancels {}; its message must name each cancelled number",
            unnamed.join(", ")
        )
    })
}
