use super::replacement::replace_with_permissions;
use crate::system_access::fs_with_context::{self as fs, Permissions, present};
use anyhow::{Context as _, Result, ensure};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const GONE_OR_IN_USE: [ErrorKind; 3] = [
    ErrorKind::NotFound,
    ErrorKind::NotADirectory,
    ErrorKind::DirectoryNotEmpty,
];

#[derive(PartialEq, Eq)]
pub(super) struct Stored {
    pub content: Vec<u8>,
    pub permissions: Permissions,
}

impl Stored {
    pub fn read(path: &Path) -> Result<Option<Self>> {
        let Some(content) = present(fs::read(path))? else {
            return Ok(None);
        };
        Ok(Some(Self {
            content,
            permissions: fs::metadata(path)?.permissions(),
        }))
    }
}

pub(super) struct Original {
    path: PathBuf,
    stored: Option<Stored>,
    missing_parents: Vec<PathBuf>,
}

impl Original {
    pub fn of(path: PathBuf) -> Result<Self> {
        let link = present(fs::symlink_metadata(&path))?
            .is_some_and(|found| found.file_type().is_symlink());
        ensure!(
            !link,
            "{} is a symbolic link, which a proposal does not replace; nothing was applied; propose the file it leads to",
            path.display()
        );
        Ok(Self {
            stored: Stored::read(&path)?,
            missing_parents: missing_parents(&path)?,
            path,
        })
    }
    pub fn stored(&self) -> Option<&Stored> {
        self.stored.as_ref()
    }
    pub fn replace(&self, proposed: &Stored) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        write(&self.path, proposed)
    }
    pub fn restore(&self) -> Result<()> {
        if let Some(stored) = &self.stored {
            let untouched = Stored::read(&self.path)?.as_ref() == Some(stored);
            return if untouched {
                Ok(())
            } else {
                write(&self.path, stored)
            };
        }
        present(fs::remove_file(&self.path))?;
        for parent in &self.missing_parents {
            remove_empty(parent)?;
        }
        Ok(())
    }
}

fn write(path: &Path, stored: &Stored) -> Result<()> {
    replace_with_permissions(path, &stored.content, stored.permissions.clone())
        .with_context(|| format!("replace {}", path.display()))
}

fn missing_parents(path: &Path) -> Result<Vec<PathBuf>> {
    let mut missing = Vec::new();
    for parent in path.ancestors().skip(1) {
        let found = present(fs::symlink_metadata(parent))?.is_some();
        if found {
            break;
        }
        missing.push(parent.to_owned());
    }
    Ok(missing)
}

fn remove_empty(directory: &Path) -> Result<()> {
    match fs::remove_dir(directory) {
        Err(error) if GONE_OR_IN_USE.contains(&error.kind()) => Ok(()),
        removed => Ok(removed?),
    }
}
