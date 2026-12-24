// DECISION: D191
use crate::command_runner::sandbox::catalog_run;
use crate::project_memory::{reset_state, state_holds_notes, state_template};
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::{Repository, Revisions};
use anyhow::{Result, ensure};
use std::path::{Path, PathBuf};

const RESET: &str = "Reset State before integration";

pub(super) struct State {
    root: PathBuf,
    path: String,
    file: PathBuf,
    template: String,
    skill: PathBuf,
}

enum Fault {
    Empty,
    Unchanged,
}

impl State {
    pub(super) fn of(context: &Context) -> Result<Self> {
        let memory = &context.config.paths.memory;
        Ok(Self {
            root: context.root.clone(),
            path: format!("{memory}/State.md"),
            file: fs::relative(&context.root, memory)?.join("State.md"),
            template: state_template(),
            skill: fs::relative(&context.root, &context.config.paths.skills)?
                .join("edit-state/SKILL.md"),
        })
    }

    pub(super) fn guard(&self, repository: &Repository<'_>) -> Result<i32> {
        let Some(fault) = self.fault(repository)? else {
            return Ok(0);
        };
        let file = self.file.display();
        let skill = self.skill.display();
        let path = &self.path;
        console::stderr(match fault {
            Fault::Empty => format!(
                "{file} is the empty State template; describe the VAC of this commit in it as {skill} directs, or to amend the last commit first restore its State with `git restore --staged --worktree {path}` and update it if the amend adds work"
            ),
            Fault::Unchanged => format!(
                "{file} in this commit is still the State of the previous commit; describe the VAC of this commit in it as {skill} directs and commit it together with the change"
            ),
        });
        Ok(1)
    }

    fn fault(&self, repository: &Repository<'_>) -> Result<Option<Fault>> {
        let staged = repository.staged_changes()?;
        let recorded = repository.run(&["show", &format!(":{}", self.path)])?;
        let carries_work = staged.iter().any(|path| *path != self.path);
        let rewritten = staged.contains(&self.path);
        let empty = recorded == self.template.as_bytes();
        if empty {
            // DECISION: D285
            let emptied_by_agent = rewritten && catalog_run(&self.root)?;
            let refused = carries_work || emptied_by_agent;
            return Ok(refused.then_some(Fault::Empty));
        }
        let stale = carries_work && !rewritten;
        Ok(stale.then_some(Fault::Unchanged))
    }

    pub(super) fn reset(&self, repository: &Repository<'_>) -> Result<()> {
        let committed = self.committed(repository)?;
        let notes = state_holds_notes(&self.file, &committed)?;
        if notes {
            self.stage_template(repository)?;
            console::stderr(format!(
                "{} holds notes that this commit does not carry; they stay in the file, stage them with the next commit",
                self.file.display()
            ));
            return Ok(());
        }
        self.empty(repository)
    }

    fn committed(&self, repository: &Repository<'_>) -> Result<Vec<u8>> {
        let Some(head) = repository.head()? else {
            return Ok(Vec::new());
        };
        let listed = repository.run(&["ls-tree", "--name-only", &head, "--", &self.path])?;
        let absent = listed.is_empty();
        if absent {
            return Ok(Vec::new());
        }
        repository.read(&head, Path::new(&self.path))
    }

    fn empty(&self, repository: &Repository<'_>) -> Result<()> {
        reset_state(&self.file)?;
        repository.run(&["add", "--", &self.path])?;
        Ok(())
    }

    fn stage_template(&self, repository: &Repository<'_>) -> Result<()> {
        let template = tempfile::NamedTempFile::new()?;
        fs::write(template.path(), &self.template)?;
        let source = template.path().display().to_string();
        let stored = repository.run(&["hash-object", "-w", "--no-filters", "--", &source])?;
        let object = String::from_utf8(stored)?;
        let entry = format!(
            "100644,{object},{path}",
            object = object.trim(),
            path = self.path
        );
        repository.run(&["update-index", "--add", "--cacheinfo", &entry])?;
        Ok(())
    }

    pub(super) fn excluded(&self) -> String {
        format!(":(exclude){}", self.path)
    }

    pub(super) fn commit_reset(
        &self,
        repository: &Repository<'_>,
        mut run: impl FnMut(&[&str]) -> Result<i32>,
    ) -> Result<i32> {
        let committed = self.committed(repository)?;
        let notes = state_holds_notes(&self.file, &committed)?;
        ensure!(
            !notes,
            "{} holds uncommitted notes; commit them with their VAC or restore State before integration",
            self.file.display()
        );
        self.empty(repository)?;
        let already_reset = committed == self.template.as_bytes();
        if already_reset {
            return Ok(0);
        }
        run(&["commit", "-qm", RESET])
    }

    pub(super) fn reset_by(
        &self,
        repository: &Repository<'_>,
        commit: Revisions<'_>,
        subject: &str,
    ) -> Result<bool> {
        let titled = subject == RESET;
        Ok(titled && repository.changed_paths(commit)? == [self.path.as_str()])
    }
}
