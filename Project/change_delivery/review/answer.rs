// DECISION: D296
use crate::settings_model::project_model::{Agent, Context as ProjectContext};
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::{Entry, Replay, Replayed, Repository, Revisions};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

const ANSWER: &str = "Reviewed: ";
const RESULTS: &str = "results";
const SKILL: &str = "SKILL.md";
const INSTRUCTIONS: [&str; 5] = [
    SKILL,
    "AGENTS.md",
    "AGENTS.override.md",
    "CLAUDE.md",
    "CLAUDE.local.md",
];
const GUIDE: &str = "`just skill review-branch` tells how a new agent reads the branch and where its answer is kept";

struct Branch<'a> {
    repository: &'a Repository<'a>,
    fork: String,
    pin: Option<&'a Path>,
    memory: PathBuf,
    files: BTreeMap<String, Entry>,
}

pub fn answered(repository: &Repository<'_>, context: &ProjectContext) -> Result<()> {
    let base = &context.config.git.base;
    let memory = fs::relative(&context.root, &context.config.paths.memory)?;
    let branch = Branch {
        repository,
        fork: repository
            .fork(Revisions {
                from: base,
                to: "HEAD",
            })?
            .with_context(|| format!("the branch shares no history with {base}"))?,
        pin: context.protection.pin(),
        memory: memory.strip_prefix(&context.root)?.to_owned(),
        files: repository.tree("HEAD")?,
    };
    let own = repository.changed_paths(Revisions {
        from: &branch.fork,
        to: "HEAD",
    })?;
    let needed = own.iter().any(|path| branch.reviewable(path));
    let needless = !needed;
    if needless {
        return Ok(());
    }
    let mut refusals = Vec::new();
    for revision in branch.answers(&own)? {
        match branch.covered(&revision) {
            Ok(()) => return Ok(()),
            Err(refusal) => refusals.push(format!("{refusal:#}")),
        }
    }
    let unread = refusals.is_empty();
    if unread {
        bail!(
            "no agent has reviewed this branch, and it changes more than cards and ordinary documents; {GUIDE}"
        );
    }
    bail!("{}\n{GUIDE}", refusals.join("\n"))
}

impl Branch<'_> {
    fn answers(&self, own: &[String]) -> Result<BTreeSet<String>> {
        let mut revisions = BTreeSet::new();
        for path in own.iter().filter(|path| self.holds_results(path)) {
            let text = self.repository.read("HEAD", Path::new(path))?;
            let text = String::from_utf8_lossy(&text);
            let named = text.lines().filter_map(|line| line.strip_prefix(ANSWER));
            revisions.extend(named.map(|revision| revision.trim().to_owned()));
        }
        Ok(revisions)
    }

    fn covered(&self, revision: &str) -> Result<()> {
        let resolved = self
            .repository
            .resolve(revision)
            .with_context(|| format!("the review names {revision}, which is no commit here"))?;
        ensure!(
            resolved == revision,
            "the review names {revision}; it must name the full commit hash {resolved}"
        );
        let Replayed { tree, conflicts } = self.repository.replayed(Replay {
            revision,
            onto: &self.fork,
        })?;
        let changed = self.repository.changed_paths(Revisions {
            from: &tree,
            to: "HEAD",
        })?;
        let unread: BTreeSet<String> = changed
            .into_iter()
            .chain(conflicts)
            .filter(|path| self.reviewable(path))
            .collect();
        ensure!(
            unread.is_empty(),
            "the review of this branch answers for the older commit {revision}; changed since then:\n  {}",
            unread.into_iter().collect::<Vec<_>>().join("\n  ")
        );
        Ok(())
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
        let named = INSTRUCTIONS.iter().any(|name| file.ends_with(name));
        let in_skill = file.ancestors().skip(1).any(|directory| {
            let skill = directory.join(SKILL);
            skill
                .to_str()
                .is_some_and(|skill| self.files.contains_key(skill))
        });
        let of_an_agent = Agent::ALL
            .into_iter()
            .flat_map(Agent::directories)
            .any(|directory| file.iter().any(|part| part == *directory));
        let instructs = named || in_skill || of_an_agent;
        markdown && !instructs
    }
}
