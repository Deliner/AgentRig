// DECISION: D028
// DECISION: D043
// DECISION: D255
// DECISION: D256
use crate::shared::fs_with_context as fs;
use crate::structural_lint::rule_identities::CONTRACT_FILENAME;
use anyhow::{Result, ensure};
use serde::{Deserialize, de::IgnoredAny};
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

// DECISION: D070
const PLACEHOLDER_PURPOSES: &[&str] = &[
    "todo",
    "tbd",
    "fixme",
    "wip",
    "xxx",
    "na",
    "none",
    "placeholder",
    "description",
    "purpose",
    "module",
    "directory",
    "package",
    "folder",
    "file",
    "code",
    "stuff",
    "misc",
    "various",
    "temporary",
];

// DECISION: D079
const DEFAULT_DEPENDENTS: usize = 6;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Declaration {
    purpose: String,
    #[serde(default)]
    files: BTreeMap<String, String>,
    #[serde(default)]
    directories: BTreeMap<String, String>,
    // DECISION: D079
    #[serde(default)]
    dependents: Option<usize>,
    // DECISION: D258
    #[serde(default, rename = "group")]
    _group: Option<IgnoredAny>,
}
// DECISION: D129
impl Declaration {
    pub(super) fn purpose(&self) -> &str {
        &self.purpose
    }
    pub(super) fn files(&self) -> &BTreeMap<String, String> {
        &self.files
    }
    pub(super) fn directories(&self) -> &BTreeMap<String, String> {
        &self.directories
    }
    pub(super) fn dependents(&self) -> usize {
        self.dependents.unwrap_or(DEFAULT_DEPENDENTS)
    }
}

pub struct Description {
    pub purpose: String,
    pub role: String,
}

#[derive(Clone, Copy)]
pub struct Rooted<'a> {
    pub root: &'a Path,
    pub path: &'a Path,
}

impl Rooted<'_> {
    pub(in crate::structural_lint::architecture) fn absolute(self) -> PathBuf {
        self.root.join(self.path)
    }

    pub fn describe(self) -> Option<Description> {
        let root = self.root;
        let path = self
            .path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let declaration = Rooted { root, path }.declaration().ok()?;
        let role = declaration
            .files
            .get(self.path.file_name()?.to_str()?)?
            .clone();
        Some(Description {
            purpose: declaration.purpose,
            role,
        })
    }

    pub(super) fn declaration(self) -> Result<Declaration> {
        let Self {
            root,
            path: directory,
        } = self;
        ensure!(
            directory == Path::new(".") || relative(directory),
            "invalid directory path"
        );
        let path = self.absolute().join(CONTRACT_FILENAME);
        ensure!(
            fs::symlink_metadata(&path)?.is_file(),
            "contract must be a regular file"
        );
        ensure!(
            fs::canonicalize(&path)?.starts_with(fs::canonicalize(root)?),
            "contract escapes project root"
        );
        let declaration: Declaration =
            crate::shared::strict_yaml::read(&path, |path| fs::read_to_string(path))?;
        let purpose = declaration.purpose.trim();
        ensure!(
            !purpose.is_empty() && !declaration.purpose.contains(['\n', '\r']),
            "purpose must describe the directory responsibility on one nonempty line"
        );
        let gist = purpose
            .trim_matches(|character: char| !character.is_alphanumeric())
            .to_ascii_lowercase();
        ensure!(
            !gist.is_empty() && !PLACEHOLDER_PURPOSES.contains(&gist.as_str()),
            "purpose must state the real directory responsibility, not a placeholder"
        );
        Ok(declaration)
    }
}

fn relative(path: &Path) -> bool {
    !path.as_os_str().is_empty() && path.components().all(normal)
}

fn normal(part: Component<'_>) -> bool {
    match part {
        Component::Normal(_) => true,
        Component::Prefix(_) | Component::RootDir | Component::CurDir | Component::ParentDir => {
            false
        }
    }
}
