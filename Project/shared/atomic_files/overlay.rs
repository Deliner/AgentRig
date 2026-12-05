use super::replacement::replace_with_permissions;
use crate::shared::fs_with_context::{self as fs, Permissions, present};
use anyhow::Result;
use std::path::{Path, PathBuf};

pub struct Overlay<'a> {
    pub mirror: &'a Path,
    pub root: &'a Path,
}

struct Original {
    path: PathBuf,
    saved: Option<Saved>,
}

struct Saved {
    content: Vec<u8>,
    permissions: Permissions,
}

pub struct Applied {
    mirror: PathBuf,
    originals: Vec<Original>,
}

impl Overlay<'_> {
    pub fn apply(&self) -> Result<Applied> {
        let mut applied = Applied {
            mirror: self.mirror.to_owned(),
            originals: Vec::new(),
        };
        for relative in files(self.mirror)? {
            let path = self.root.join(&relative);
            let saved = match present(fs::read(&path))? {
                Some(content) => Some(Saved {
                    content,
                    permissions: fs::metadata(&path)?.permissions(),
                }),
                None => None,
            };
            let original = Original { path, saved };
            let written = replace(&original, &self.mirror.join(&relative));
            applied.originals.push(original);
            if let Err(error) = written {
                applied.restore()?;
                return Err(error);
            }
        }
        Ok(applied)
    }
    // DECISION: D218
    pub fn propose(&self, relative: &Path, content: &[u8]) -> Result<()> {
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
        Ok(!files(self.mirror)?.is_empty())
    }
}

impl Applied {
    pub fn restore(self) -> Result<()> {
        for original in self.originals {
            match original.saved {
                Some(saved) => {
                    replace_with_permissions(&original.path, &saved.content, saved.permissions)?;
                }
                None => {
                    present(fs::remove_file(&original.path))?;
                }
            }
        }
        Ok(())
    }
    pub fn commit(self) -> Result<()> {
        let applied = !self.originals.is_empty();
        if applied {
            // DECISION: D213 recursive-deletion
            fs::remove_dir_all(&self.mirror)?;
        }
        Ok(())
    }
}

fn replace(original: &Original, source: &Path) -> Result<()> {
    let parent = original
        .path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("overlay path has no parent"))?;
    fs::create_dir_all(parent)?;
    let permissions = match &original.saved {
        Some(saved) => saved.permissions.clone(),
        None => fs::metadata(source)?.permissions(),
    };
    replace_with_permissions(&original.path, &fs::read(source)?, permissions)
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
