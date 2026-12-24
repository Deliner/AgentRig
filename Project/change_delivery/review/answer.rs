// DECISION: D294
use crate::settings_model::project_model::Context as ProjectContext;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::{Entry, Repository, Revisions};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

const ANSWER: &str = "Reviewed: ";
const RESULTS: &str = "results";
const SKILL: &str = "SKILL.md";
const INSTRUCTIONS: [&str; 3] = [SKILL, "AGENTS.md", "CLAUDE.md"];
const GUIDE: &str = "`just skill review-branch` tells how a new agent reads the branch and where its answer is kept";

struct Branch<'a> {
    repository: &'a Repository<'a>,
    base: &'a str,
    pin: Option<&'a Path>,
    memory: PathBuf,
    files: BTreeMap<String, Entry>,
}

struct Answer {
    revision: String,
    unread: Vec<String>,
}

pub fn answered(repository: &Repository<'_>, context: &ProjectContext) -> Result<()> {
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    let branch = Branch {
        repository,
        base: &context.config.git.base,
        pin: context.protection.pin(),
        memory: memory.strip_prefix(&context.root)?.to_owned(),
        files: repository.tree("HEAD")?,
    };
    let own = branch.own_paths("HEAD")?;
    let needed = own.iter().any(|path| branch.reviewable(path));
    let needless = !needed;
    if needless {
        return Ok(());
    }
    let answers = branch.answers(&own)?;
    let Some(closest) = answers.iter().min_by_key(|answer| answer.unread.len()) else {
        bail!(
            "no agent has reviewed this branch, and it changes more than cards and ordinary documents; {GUIDE}"
        );
    };
    let Answer { revision, unread } = closest;
    ensure!(
        unread.is_empty(),
        "the review of this branch answers for the older commit {revision}; changed since then:\n  {changed}\n{GUIDE}",
        changed = unread.join("\n  ")
    );
    Ok(())
}

impl Branch<'_> {
    fn own_paths(&self, revision: &str) -> Result<BTreeSet<String>> {
        let branched = Revisions {
            from: self.base,
            to: revision,
        };
        let fork = self
            .repository
            .fork(branched)?
            .with_context(|| format!("{revision} shares no history with {}", self.base))?;
        let changed = self.repository.changed_paths(Revisions {
            from: &fork,
            to: revision,
        })?;
        Ok(changed.into_iter().collect())
    }

    fn answers(&self, own: &BTreeSet<String>) -> Result<Vec<Answer>> {
        let mut revisions = BTreeSet::new();
        for path in own.iter().filter(|path| self.holds_results(path)) {
            let text = self.repository.read("HEAD", Path::new(path))?;
            let text = String::from_utf8_lossy(&text);
            let named = text.lines().filter_map(|line| line.strip_prefix(ANSWER));
            revisions.extend(named.map(|revision| revision.trim().to_owned()));
        }
        revisions
            .into_iter()
            .map(|revision| self.answer(own, revision))
            .collect()
    }

    fn answer(&self, own: &BTreeSet<String>, revision: String) -> Result<Answer> {
        let resolved = self
            .repository
            .resolve(&revision)
            .with_context(|| format!("the review names {revision}, which is no commit here"))?;
        ensure!(
            resolved == revision,
            "the review names {revision}; it must name the full commit hash {resolved}"
        );
        let read = self.own_paths(&revision)?;
        let changed = self.repository.changed_paths(Revisions {
            from: &revision,
            to: "HEAD",
        })?;
        let unread: Vec<String> = changed
            .into_iter()
            .filter(|path| own.contains(path) || read.contains(path))
            .filter(|path| self.reviewable(path))
            .collect();
        Ok(Answer { revision, unread })
    }

    fn holds_results(&self, path: &str) -> bool {
        let file = Path::new(path);
        let kept = file.starts_with(&self.memory) && self.files.contains_key(path);
        kept && file.iter().any(|part| part == RESULTS)
    }

    fn reviewable(&self, path: &str) -> bool {
        let file = Path::new(path);
        let recorded = file.starts_with(&self.memory) || self.pin == Some(file);
        let settled = recorded || self.ordinary_document(file);
        !settled
    }

    fn ordinary_document(&self, file: &Path) -> bool {
        let markdown = file.extension().is_some_and(|extension| extension == "md");
        let instructs = INSTRUCTIONS.iter().any(|name| file.ends_with(name));
        let in_skill = file.ancestors().skip(1).any(|directory| {
            let skill = directory.join(SKILL);
            skill
                .to_str()
                .is_some_and(|skill| self.files.contains_key(skill))
        });
        markdown && !instructs && !in_skill
    }
}
