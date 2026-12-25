// DECISION: D246
// DECISION: D261
use super::content::Changed;
use crate::settings_model::paths::globs;
use crate::settings_model::project_model::{Context, FILE as PROJECT, Mode, Protection, module};
use crate::structural_lint::clippy_settings::holds_settings;
use crate::structural_lint::lint_files::{
    Marks, Revised, weakened_checks, weakened_clippy, weakened_lint, weakened_project,
    weakened_rust,
};
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::{Entry, Repository};
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const INCOMPARABLE: &str = "settings that cannot be compared with the committed ones";

pub struct Waiting {
    pub changed: Changed,
    pub weakened: Vec<String>,
}
impl Waiting {
    pub fn weakening(&self) -> Option<String> {
        let weakens = !self.weakened.is_empty();
        let path = &self.changed.path;
        weakens.then(|| format!("{path}: {}", self.weakened.join(", ")))
    }
}

pub(super) struct Texts {
    pub committed: Option<String>,
    pub current: Option<String>,
}

#[derive(Clone, Copy)]
pub(super) enum Subject {
    Lint,
    Checks,
    Project,
    Rust,
    Clippy,
}

pub(super) struct Judge<'a> {
    context: &'a Context,
    mode: Mode,
    marks: Marks,
    clippy_held: bool,
}
impl<'a> Judge<'a> {
    pub fn of(
        context: &'a Context,
        mode: Mode,
        committed: &BTreeMap<String, Entry>,
    ) -> Result<Self> {
        let sources = globs(&context.committed.sources)?;
        let started = committed.keys().any(|path| sources.is_match(path));
        let marks = if started { Marks::Weaken } else { Marks::Free };
        let clippy_held = committed.keys().any(|path| holds_settings(Path::new(path)));
        Ok(Self {
            context,
            mode,
            marks,
            clippy_held,
        })
    }
    pub fn waiting(
        &self,
        repository: &Repository<'_>,
        changed: &Changed,
    ) -> Result<Option<Waiting>> {
        let mode = self.mode;
        let lint = self.reaches(&changed.path, Protection::holds_lint);
        let awaits = self.reaches(&changed.path, |protection, path| {
            protection.awaits_approval(path, mode)
        });
        let listed = awaits && !lint;
        let found = self.found(repository, changed)?;
        Ok(Some(found).filter(|found| listed || !found.weakened.is_empty()))
    }
    pub fn touching(
        &self,
        repository: &Repository<'_>,
        changed: &Changed,
    ) -> Result<Option<Waiting>> {
        let touched = self.reaches(&changed.path, Protection::touched);
        let found = self.found(repository, changed)?;
        Ok(Some(found).filter(|found| touched || !found.weakened.is_empty()))
    }
    fn found(&self, repository: &Repository<'_>, changed: &Changed) -> Result<Waiting> {
        let weakened = match self.subject(&changed.path) {
            Some(subject) => {
                let texts = Texts {
                    committed: changed.change.before.text(repository)?,
                    current: changed.change.after.text(repository)?,
                };
                self.weakened(subject, texts)
            }
            None => Vec::new(),
        };
        Ok(Waiting {
            changed: changed.clone(),
            weakened,
        })
    }
    pub fn weakened(&self, subject: Subject, texts: Texts) -> Vec<String> {
        let Texts { committed, current } = texts;
        let (Some(committed), Some(staged)) = (&committed, &current) else {
            return self.incomparable(subject, committed.as_deref());
        };
        let revised = Revised {
            committed,
            staged,
            marks: self.marks,
        };
        match subject {
            Subject::Lint => weakened_lint(revised),
            Subject::Checks => weakened_checks(revised),
            Subject::Project => weakened_project(revised),
            Subject::Rust => weakened_rust(revised),
            Subject::Clippy => weakened_clippy(revised),
        }
    }
    pub fn subject(&self, path: &str) -> Option<Subject> {
        let lint = self.reaches(path, Protection::holds_lint);
        if lint {
            return Some(Subject::Lint);
        }
        let checks = path == module("checks");
        if checks {
            return Some(Subject::Checks);
        }
        let rust = path == module("rust");
        if rust {
            return Some(Subject::Rust);
        }
        let clippy = holds_settings(Path::new(path));
        if clippy {
            return Some(Subject::Clippy);
        }
        (path == PROJECT).then_some(Subject::Project)
    }
    fn incomparable(&self, subject: Subject, committed: Option<&str>) -> Vec<String> {
        let created = committed.is_none();
        let free = match subject {
            Subject::Checks | Subject::Rust => created,
            Subject::Clippy => created && !self.clippy_held,
            Subject::Lint | Subject::Project => false,
        };
        let refused = (!free).then(|| INCOMPARABLE.to_owned());
        refused.into_iter().collect()
    }
    fn reaches(&self, path: &str, holds: impl Fn(&Protection, &Path) -> bool) -> bool {
        let protection = &self.context.protection;
        let named = holds(protection, Path::new(path));
        let spelled = self.spelled(path);
        named || spelled.is_some_and(|spelled| holds(protection, &spelled))
    }
    fn spelled(&self, path: &str) -> Option<PathBuf> {
        let certain = path.is_ascii();
        if certain {
            None
        } else {
            fs::rooted(&self.context.root, path)
        }
    }
}
