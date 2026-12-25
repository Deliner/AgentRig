use crate::settings_model::project_model::Context as Project;
use crate::system_access::content_digest::{digest, hex};
use crate::system_access::fs_with_context::{self as fs, PermissionsExt};
use crate::system_access::parallel_map::in_parallel;
use crate::system_access::vcs::Repository;
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(super) enum Tree {
    Staged,
    Working,
}

pub(super) fn fingerprint(context: &Project, origin: &Path, tree: Tree) -> Result<String> {
    let paths = match tree {
        Tree::Staged => {
            let repository = Repository::require(origin, "index checking")?;
            with_added_files(&repository, context, repository.staged_files()?)?
        }
        Tree::Working => working_paths(origin)?,
    };
    project_fingerprint(context, paths)
}

pub(super) fn revision_fingerprint(
    context: &Project,
    origin: &Path,
    revision: &str,
) -> Result<String> {
    let repository = Repository::require(origin, "revision checking")?;
    let committed: Vec<String> = repository.tree(revision)?.into_keys().collect();
    let paths = with_added_files(&repository, context, committed)?;
    project_fingerprint(context, paths)
}

fn with_added_files(
    repository: &Repository<'_>,
    export: &Project,
    mut files: Vec<String>,
) -> Result<Vec<PathBuf>> {
    files.extend(repository.exported_files(&export.root)?);
    Ok(files.into_iter().map(PathBuf::from).collect())
}

fn project_fingerprint(context: &Project, mut paths: Vec<PathBuf>) -> Result<String> {
    paths.retain(|path| !path.starts_with(&context.config.paths.runtime));
    fingerprint_paths(&context.root, paths)
}

fn fingerprint_paths(tree: &Path, mut paths: Vec<PathBuf>) -> Result<String> {
    paths.sort();
    paths.dedup();
    let entries = in_parallel(&paths, |path| Entry::read(&tree.join(path)))?;
    let mut digest = Sha256::new();
    for (path, entry) in paths.iter().zip(entries) {
        feed(&mut digest, path.as_os_str().as_encoded_bytes())?;
        entry?.feed(&mut digest)?;
    }
    Ok(hex(&digest.finalize()))
}
fn feed(digest: &mut Sha256, bytes: &[u8]) -> Result<()> {
    digest.update(u64::try_from(bytes.len())?.to_le_bytes());
    digest.update(bytes);
    Ok(())
}
enum Entry {
    Absent,
    Symlink(PathBuf),
    File { executable: u32, content: Vec<u8> },
    Directory,
    Repository { head: Option<String>, files: String },
}
impl Entry {
    fn read(path: &Path) -> Result<Self> {
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(error) if error.missing() => return Ok(Self::Absent),
            Err(error) => return Err(error.into()),
        };
        let symlink = meta.file_type().is_symlink();
        let file = meta.is_file();
        if symlink {
            return Ok(Self::Symlink(fs::read_link(path)?));
        }
        if file {
            let executable = meta.permissions().mode() & 0o111;
            let content = Sha256::digest(fs::read(path)?).to_vec();
            return Ok(Self::File {
                executable,
                content,
            });
        }
        let Some(repository) = Repository::discover(path)? else {
            return Ok(Self::Directory);
        };
        Ok(Self::Repository {
            head: repository.head()?,
            files: fingerprint_paths(path, working_paths(path)?)?,
        })
    }
    fn feed(&self, digest: &mut Sha256) -> Result<()> {
        match self {
            Self::Absent => feed(digest, b"absent"),
            Self::Symlink(target) => {
                feed(digest, b"symlink")?;
                feed(digest, target.as_os_str().as_encoded_bytes())
            }
            Self::File {
                executable,
                content,
            } => {
                feed(digest, &executable.to_le_bytes())?;
                feed(digest, content)
            }
            Self::Directory => feed(digest, b"directory"),
            Self::Repository { head, files } => {
                feed(digest, b"repository")?;
                feed(digest, head.as_deref().unwrap_or_default().as_bytes())?;
                feed(digest, files.as_bytes())
            }
        }
    }
}
fn working_paths(root: &Path) -> Result<Vec<PathBuf>> {
    if let Some(repository) = Repository::discover(root)? {
        let files = repository.working_files()?;
        return Ok(files.into_iter().map(PathBuf::from).collect());
    }
    let mut walk = Walk {
        root,
        paths: Vec::new(),
    };
    walk.visit(Path::new(""))?;
    Ok(walk.paths)
}
struct Walk<'a> {
    root: &'a Path,
    paths: Vec<PathBuf>,
}
impl Walk<'_> {
    fn visit(&mut self, parent: &Path) -> Result<()> {
        for entry in fs::read_dir(self.root.join(parent))? {
            let entry = entry?;
            let path = parent.join(entry.file_name());
            let directory = entry.file_type()?.is_dir();
            if directory {
                self.visit(&path)?;
            } else {
                self.paths.push(path);
            }
        }
        Ok(())
    }
}

pub fn native_index(root: &Path) -> Result<String> {
    let repository =
        Repository::discover(root)?.context("a VCS repository is required for --staged")?;
    Ok(digest(&repository.index_entries()?))
}

pub(super) fn index(root: &Path) -> Result<String> {
    Ok(digest(&Repository::new(root).index_entries()?))
}

pub(super) fn head(root: &Path) -> Result<Option<String>> {
    Ok(Repository::discover(root)?
        .map(|repository| repository.head())
        .transpose()?
        .flatten())
}
