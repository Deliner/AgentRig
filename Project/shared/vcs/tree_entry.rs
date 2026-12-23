use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path};

pub fn validate_entry_path(name: &str) -> Result<()> {
    let present = !name.is_empty() && !name.contains('\0');
    let plain_segments = name.split('/').all(|part| !matches!(part, "" | "." | ".."));
    let normal_components = Path::new(name).components().all(|part| match part {
        Component::Normal(value) => value != ".git",
        Component::Prefix(_) | Component::RootDir | Component::CurDir | Component::ParentDir => {
            false
        }
    });
    let normal = present && plain_segments && normal_components;
    ensure!(normal, "unsafe VCS export path: {name}");
    Ok(())
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FileKind {
    File,
    Executable,
    Symlink,
    Submodule,
}

#[derive(Debug)]
pub struct Entry {
    pub kind: FileKind,
    pub object: String,
}

pub struct Replaced {
    pub before: Option<Entry>,
    pub after: Option<Entry>,
}
