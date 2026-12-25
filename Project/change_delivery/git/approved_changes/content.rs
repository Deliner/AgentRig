use crate::system_access::vcs::{Entry, FileKind, Replaced, Repository};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Content {
    Stored { kind: FileKind, object: String },
    Absent,
}
#[derive(Clone, Copy)]
pub struct File<'a> {
    pub kind: FileKind,
    pub object: &'a str,
}
impl Content {
    pub fn of(entry: Option<&Entry>) -> Self {
        entry.map_or(Self::Absent, |entry| Self::Stored {
            kind: entry.kind,
            object: entry.object.clone(),
        })
    }
    pub fn file(&self) -> Option<File<'_>> {
        let Self::Stored { kind, object } = self else {
            return None;
        };
        match kind {
            FileKind::File | FileKind::Executable => Some(File {
                kind: *kind,
                object,
            }),
            FileKind::Symlink | FileKind::Submodule => None,
        }
    }
    pub fn text(&self, repository: &Repository<'_>) -> Result<Option<String>> {
        let Some(file) = self.file() else {
            return Ok(None);
        };
        let bytes = repository.run(&["cat-file", "blob", file.object])?;
        let Ok(text) = String::from_utf8(bytes) else {
            return Ok(None);
        };
        Ok(Some(text))
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Change {
    pub before: Content,
    pub after: Content,
}
impl From<Replaced> for Change {
    fn from(replaced: Replaced) -> Self {
        Self {
            before: Content::of(replaced.before.as_ref()),
            after: Content::of(replaced.after.as_ref()),
        }
    }
}

#[derive(Clone)]
pub struct Changed {
    pub path: String,
    pub change: Change,
}

pub(super) fn committed(repository: &Repository<'_>) -> Result<BTreeMap<String, Entry>> {
    match repository.head()? {
        Some(head) => repository.tree(&head),
        None => Ok(BTreeMap::new()),
    }
}

#[derive(Clone, Copy)]
pub(super) struct Trees<'a> {
    pub before: &'a BTreeMap<String, Entry>,
    pub after: &'a BTreeMap<String, Entry>,
}
impl Trees<'_> {
    pub fn changes(self, paths: Vec<String>) -> Vec<Changed> {
        let changed = paths.into_iter().map(|path| Changed {
            change: Change {
                before: Content::of(self.before.get(&path)),
                after: Content::of(self.after.get(&path)),
            },
            path,
        });
        changed.collect()
    }
}
