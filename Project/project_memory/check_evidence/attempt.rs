use super::input_fingerprint;
use super::record::{Record, ResultRecord, Source, read};
use crate::settings_model::project_model::Check;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub enum Input {
    Worktree,
    Index(String),
    Revision(String),
}

pub struct Attempt {
    path: PathBuf,
    record: Record,
    previous: Option<Record>,
}

impl Attempt {
    pub fn start(
        context: &Context,
        origin: &Path,
        input: Input,
        only: Option<&str>,
    ) -> Result<Self> {
        let (source, selected) = match input {
            Input::Worktree => (Source::Worktree, None),
            Input::Index(index) => (Source::Index(index), None),
            Input::Revision(revision) => (Source::Revision, Some(revision)),
        };
        let directory = fs::relative(origin, &context.config.paths.runtime)?;
        let path = directory.join("checks.json");
        let mut record = Record {
            timestamp: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
            revision: match selected {
                Some(revision) => Some(revision),
                None => input_fingerprint::head(origin)?,
            },
            source,
            fingerprint: String::new(),
            only: only.map(str::to_owned),
            selective: false,
            status: "unfinished".into(),
            code: None,
            results: Vec::new(),
        };
        record.fingerprint = record.fingerprint(context, origin)?;
        let attempt = Self {
            previous: read(&path)?,
            path,
            record,
        };
        attempt.save()?;
        Ok(attempt)
    }
    pub fn exported_revision(&self) -> Option<&str> {
        self.record.exported_revision()
    }
    pub fn selective(&mut self) -> Result<()> {
        self.record.selective = true;
        self.save()
    }
    pub fn rerun(&self, root: &Path, id: &str) -> String {
        let mut args = vec!["check".to_owned(), "--only".into(), id.into()];
        let staged = self.record.index_fingerprint().is_some();
        if staged {
            args.push("--staged".into());
        }
        if let Some(revision) = self.exported_revision() {
            args.extend(["--revision".into(), revision.into()]);
        }
        crate::settings_model::diagnostics::rerun_command::rerun(root, &args)
    }
    pub fn checked(&mut self, check: &Check, code: i32, rerun: String) -> Result<()> {
        let prior = self
            .previous
            .as_ref()
            .and_then(|record| record.results.iter().find(|result| result.id == check.id));
        let failed = code != 0;
        let consecutive_failures = if failed {
            prior.map_or(1, |result| result.consecutive_failures.saturating_add(1))
        } else {
            0
        };
        self.record.results.push(ResultRecord {
            id: check.id.clone(),
            code,
            skill: check.skill.clone(),
            rerun,
            consecutive_failures,
        });
        self.save()
    }
    pub fn finish(&mut self, context: &Context, origin: &Path, code: i32) -> Result<bool> {
        let fingerprint = self.record.fingerprint(context, origin)?;
        let revision = match self.exported_revision() {
            Some(revision) => Some(revision.to_owned()),
            None => input_fingerprint::head(origin)?,
        };
        let index_matches = self
            .record
            .index_fingerprint()
            .map(|saved| input_fingerprint::index(origin).map(|current| current == saved))
            .transpose()?;
        let stable = fingerprint == self.record.fingerprint
            && revision == self.record.revision
            && index_matches.unwrap_or(true);
        self.record.status = if stable {
            "completed"
        } else {
            "inputs-changed"
        }
        .into();
        self.record.code = Some(code);
        self.save()?;
        Ok(stable)
    }
    fn save(&self) -> Result<()> {
        let directory = self
            .path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("runtime file has no parent"))?;
        fs::create_dir_all(directory)?;
        crate::system_access::atomic_files::save_json(&self.path, &self.record)
    }
}
