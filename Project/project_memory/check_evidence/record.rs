use super::input_fingerprint;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize)]
pub(super) struct ResultRecord {
    pub id: String,
    pub code: i32,
    pub skill: String,
    pub rerun: String,
    pub consecutive_failures: u64,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Record {
    pub timestamp: u64,
    pub revision: Option<String>,
    #[serde(default)]
    pub source: Source,
    pub fingerprint: String,
    pub only: Option<String>,
    #[serde(default)]
    pub selective: bool,
    pub status: String,
    pub code: Option<i32>,
    pub results: Vec<ResultRecord>,
}

// DECISION: D284
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Source {
    #[default]
    Worktree,
    Index(String),
    Revision,
}

impl Record {
    pub fn exported_revision(&self) -> Option<&str> {
        match self.source {
            Source::Revision => self.revision.as_deref(),
            Source::Worktree | Source::Index(_) => None,
        }
    }

    pub fn index_fingerprint(&self) -> Option<&str> {
        match &self.source {
            Source::Index(saved) => Some(saved),
            Source::Worktree | Source::Revision => None,
        }
    }

    pub fn fingerprint(&self, context: &Context, origin: &Path) -> Result<String> {
        let tree = match self.source {
            Source::Index(_) => input_fingerprint::Tree::Staged,
            Source::Worktree | Source::Revision => input_fingerprint::Tree::Working,
        };
        match self.exported_revision() {
            Some(revision) => input_fingerprint::revision_fingerprint(context, origin, revision),
            None => input_fingerprint::fingerprint(context, origin, tree),
        }
    }
}

pub(super) fn read(path: &Path) -> Result<Option<Record>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(error) if error.missing() => Ok(None),
        Err(error) => Err(error.into()),
    }
}
