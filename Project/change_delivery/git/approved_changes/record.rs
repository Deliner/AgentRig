// DECISION: D213
// DECISION: D286
use super::content::Change;
use super::exceptions::Key;
use crate::system_access::atomic_files::{load_json, save_json_creating_parent};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

const RECORD: &str = "approved";

#[derive(Clone, Default, Deserialize, Serialize)]
pub(super) struct Approvals {
    pub since: Option<String>,
    pub contents: Vec<Change>,
    pub exceptions: Vec<Key>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Record {
    paths: BTreeMap<String, Approvals>,
}
impl Record {
    pub fn read(records: &Path) -> Result<Self> {
        Ok(load_json(&records.join(RECORD))?.unwrap_or_default())
    }
    pub fn write(&self, records: &Path) -> Result<()> {
        save_json_creating_parent(&records.join(RECORD), self)
    }
    pub fn approvals(&self, path: &str) -> Approvals {
        self.paths.get(path).cloned().unwrap_or_default()
    }
    pub fn replace(&mut self, path: &str, approvals: Approvals) {
        self.paths.insert(path.to_owned(), approvals);
    }
}
