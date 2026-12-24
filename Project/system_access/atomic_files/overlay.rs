use super::atomic_json::{load_json, save_json_creating_parent};
use super::replaced_file::{Original, Stored};
use crate::system_access::content_digest::digest;
use crate::system_access::fs_with_context::{self as fs, present};
use anyhow::{Context as _, Error, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const REMAKE: &str = "nothing was applied; the agent must delete the proposed file, then write it again by its full path from the current content";

pub struct Overlay {
    pub mirror: PathBuf,
    pub root: PathBuf,
    pub bases: PathBuf,
    pub closed: Vec<PathBuf>,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Base {
    Absent,
    Content(String),
}

impl Base {
    fn of(content: Option<&[u8]>) -> Self {
        content.map_or(Self::Absent, |content| Self::Content(digest(content)))
    }
}

struct Change {
    name: String,
    base: PathBuf,
    original: Original,
    proposed: Stored,
}

pub struct Applied {
    mirror: PathBuf,
    changes: Vec<Change>,
}

impl Overlay {
    pub fn check(&self) -> Result<()> {
        self.changes().map(drop)
    }
    pub fn apply(&self) -> Result<Applied> {
        let mut applied = Applied {
            mirror: self.mirror.clone(),
            changes: Vec::new(),
        };
        for change in self.changes()? {
            let written = change.original.replace(&change.proposed);
            applied.changes.push(change);
            if let Err(error) = written {
                return Err(applied.undone(error));
            }
        }
        Ok(applied)
    }
    pub fn track(&self, written: &Path) -> Result<()> {
        let Ok(relative) = written.strip_prefix(&self.mirror) else {
            return Ok(());
        };
        let proposed = present(fs::symlink_metadata(written))?.is_some();
        if proposed {
            return Ok(());
        }
        self.record_base(relative)
    }
    // DECISION: D218
    pub fn propose(&self, relative: &Path, content: &[u8]) -> Result<()> {
        self.record_base(relative)?;
        let path = self.mirror.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        Ok(fs::write(path, content)?)
    }
    pub fn proposed(&self, relative: &Path) -> Result<Option<Vec<u8>>> {
        Ok(present(fs::read(self.mirror.join(relative)))?)
    }
    // DECISION: D266
    pub fn pending(&self) -> Result<bool> {
        Ok(!files(&self.mirror)?.is_empty())
    }
    fn base(&self, relative: &Path) -> PathBuf {
        let name = digest(relative.as_os_str().as_encoded_bytes());
        self.bases.join(name)
    }
    fn record_base(&self, relative: &Path) -> Result<()> {
        let current = fs::file(fs::read(self.root.join(relative)))?;
        save_json_creating_parent(&self.base(relative), &Base::of(current.as_deref()))
    }
    fn changes(&self) -> Result<Vec<Change>> {
        let files = files(&self.mirror)?;
        files.iter().map(|relative| self.change(relative)).collect()
    }
    fn change(&self, relative: &Path) -> Result<Change> {
        self.permit(relative)?;
        let name = relative.display().to_string();
        let original = Original::of(self.root.join(relative))?;
        let base = self.base(relative);
        let recorded: Base = load_json(&base)?.with_context(|| {
            format!("no record tells from which content of {name} its proposal was made; {REMAKE}")
        })?;
        let current = Base::of(original.stored().map(|stored| stored.content.as_slice()));
        ensure!(
            recorded == current,
            "{name} changed after its proposal was made; {REMAKE}"
        );
        let mut proposed = Stored::read(&self.mirror.join(relative))?
            .with_context(|| format!("the proposal of {name} cannot be read; {REMAKE}"))?;
        if let Some(stored) = original.stored() {
            proposed.permissions = stored.permissions.clone();
        }
        Ok(Change {
            name,
            base,
            original,
            proposed,
        })
    }
    fn permit(&self, relative: &Path) -> Result<()> {
        let root = fs::resolve(&self.root)?;
        let path = fs::resolve(&self.root.join(relative))?;
        let mut closed = false;
        for directory in &self.closed {
            closed |= path.starts_with(fs::resolve(directory)?);
        }
        let project = path.strip_prefix(&root).is_ok_and(|inside| {
            let mut parts = inside.components();
            !parts.any(|part| part.as_os_str().eq_ignore_ascii_case(".git"))
        });
        let permitted = project && !closed;
        ensure!(
            permitted,
            "the whole proposal is refused and nothing was applied: {} lies in .git, in the runtime directory of the rig or outside the project; the agent must delete it from the proposal",
            relative.display()
        );
        Ok(())
    }
}

impl Applied {
    pub fn undone(self, error: Error) -> Error {
        let failures: Vec<String> = self
            .changes
            .iter()
            .filter_map(|change| change.original.restore().err())
            .map(|failure| format!("{failure:#}"))
            .collect();
        let restored = failures.is_empty();
        if restored {
            return error.context("the previous files are restored and the proposal is kept");
        }
        error.context(format!(
            "the proposal is kept, but not every previous file could be put back: {}",
            failures.join("; ")
        ))
    }
    pub fn commit(self) -> Result<Vec<String>> {
        let applied = !self.changes.is_empty();
        if applied {
            // DECISION: D213 recursive-deletion
            fs::remove_dir_all(&self.mirror)?;
        }
        let mut names = Vec::new();
        for change in self.changes {
            present(fs::remove_file(&change.base))?;
            names.push(change.name);
        }
        Ok(names)
    }
}

fn files(mirror: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        let Some(entries) = present(fs::read_dir(mirror.join(&relative)))? else {
            continue;
        };
        for entry in entries {
            let entry = entry?;
            let path = relative.join(entry.file_name());
            let directory = entry
                .file_type()
                .map_err(|error| anyhow::anyhow!("{}: {error}", path.display()))?
                .is_dir();
            if directory {
                pending.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}
