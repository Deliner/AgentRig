use super::git::{self, PathHistory, Replay, Replayed, Revisions, Staging};
use super::tree_entry::{Entry, Replaced};
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, path::Path};

pub struct Repository<'a> {
    pub(super) root: &'a Path,
}

// DECISION: D190
pub fn initialize(root: &Path, base: &str) -> Result<()> {
    let missing = Repository::discover(root)?.is_none();
    if missing {
        git::run(root, &["init", "-q", "-b", base])?;
    }
    let unborn = git::head(root)?.is_none();
    if unborn {
        let tree = String::from_utf8(git::run(root, &["mktree"])?)?;
        let message = "Start the repository";
        let commit = git::run(root, &["commit-tree", tree.trim(), "-m", message])?;
        let commit = String::from_utf8(commit)?;
        let reference = format!("refs/heads/{base}");
        git::run(root, &["update-ref", &reference, commit.trim(), ""])?;
        git::run(root, &["symbolic-ref", "HEAD", &reference])?;
    }
    Ok(())
}

impl<'a> Repository<'a> {
    pub fn discover(root: &'a Path) -> Result<Option<Self>> {
        Ok(root.join(".git").exists().then(|| Self::new(root)))
    }

    pub fn require(root: &'a Path, action: &str) -> Result<Self> {
        Self::discover(root)?.with_context(|| format!("{action} requires a VCS repository"))
    }

    pub fn new(root: &'a Path) -> Self {
        Self { root }
    }

    pub fn run(&self, args: &[&str]) -> Result<Vec<u8>> {
        git::run(self.root, args)
    }

    pub fn command(&self, args: &[&str]) -> std::process::Command {
        git::command(self.root, args)
    }

    pub fn ancestor(&self, revisions: Revisions<'_>) -> Result<bool> {
        git::ancestor(self.root, revisions)
    }

    pub fn commit_context(&self) -> Result<(String, bool)> {
        git::commit_context(self.root)
    }

    pub fn resolve(&self, reference: &str) -> Result<String> {
        validate_revision(git::resolve(self.root, reference)?)
    }

    pub fn tip(&self, branch: &str) -> Result<String> {
        self.resolve(&format!("refs/heads/{branch}"))
    }

    pub fn head(&self) -> Result<Option<String>> {
        Ok(git::head(self.root)?
            .map(validate_revision)
            .transpose()?
            .filter(|value| value.bytes().any(|byte| byte != b'0')))
    }

    pub fn fork(&self, revisions: Revisions<'_>) -> Result<Option<String>> {
        git::fork(self.root, revisions)?
            .map(validate_revision)
            .transpose()
    }

    pub fn replayed(&self, replay: Replay<'_>) -> Result<Replayed> {
        let written = git::replayed(self.root, replay)?;
        let end = written.iter().position(|byte| *byte == 0);
        let (tree, conflicts) = written.split_at(end.context("git merge-tree wrote no tree")?);
        Ok(Replayed {
            tree: validate_revision(String::from_utf8(tree.to_vec())?)?,
            conflicts: paths(conflicts)?,
        })
    }

    pub fn parents(&self, revision: &str) -> Result<Vec<String>> {
        git::parents(self.root, revision)?
            .into_iter()
            .map(validate_revision)
            .collect()
    }

    pub fn tree(&self, revision: &str) -> Result<BTreeMap<String, Entry>> {
        git::tree(self.root, revision)
    }

    pub fn read(&self, revision: &str, path: &Path) -> Result<Vec<u8>> {
        git::run(
            self.root,
            &[
                "cat-file",
                "blob",
                &format!("{revision}:{path}", path = path.display()),
            ],
        )
    }

    pub fn committed_file(&self, path: &Path) -> Result<Option<Vec<u8>>> {
        let object = format!("HEAD:{path}", path = path.display());
        let found = ["rev-parse", "--verify", "--quiet", &object];
        let absent = self.command(&found).output()?.status.code() == Some(1);
        if absent {
            return Ok(None);
        }
        self.read("HEAD", path).map(Some)
    }

    pub fn changed_paths(&self, revisions: Revisions<'_>) -> Result<Vec<String>> {
        paths(&git::changes(self.root, revisions)?)
    }

    pub fn path_changes(&self, history: PathHistory<'_>) -> Result<Vec<Replaced>> {
        git::path_changes(self.root, history)
    }

    // DECISION: D287
    pub fn ignored(&self) -> Result<Vec<String>> {
        let arguments = [
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
        ];
        paths(&git::run(self.root, &arguments)?)
    }

    pub fn working_files(&self) -> Result<Vec<String>> {
        paths(&git::working_files(self.root)?)
    }

    pub fn staged_changes(&self) -> Result<Vec<String>> {
        paths(&git::run(
            self.root,
            &[
                "diff",
                "--cached",
                "--ignore-submodules=none",
                "--name-only",
                "--no-renames",
                "-z",
                "--",
            ],
        )?)
    }

    pub fn exported_files(&self, export: &Path) -> Result<Vec<String>> {
        paths(&git::exported_files(git::Exported {
            repository: self.root,
            directory: export,
        })?)
    }

    pub fn skipped_files(&self) -> Result<Vec<String>> {
        let entries = paths(&git::run(self.root, &["ls-files", "-t", "-z"])?)?;
        let skipped = entries.iter().filter_map(|entry| entry.strip_prefix("S "));
        Ok(skipped.map(str::to_owned).collect())
    }

    pub fn staged_files(&self) -> Result<Vec<String>> {
        paths(&git::staged_files(self.root)?)
    }

    pub fn index_entries(&self) -> Result<Vec<u8>> {
        git::index_entries(self.root)
    }

    pub fn index(&self) -> Result<BTreeMap<String, Entry>> {
        git::index(self.root)
    }

    pub fn stageable(&self, staging: Staging<'_>) -> Result<BTreeMap<String, Entry>> {
        git::stageable(self.root, staging)
    }

    pub fn staged_tree(&self) -> Result<String> {
        validate_revision(git::staged_tree(self.root)?)
    }

    pub fn export(&self, tree: &str) -> Result<tempfile::TempDir> {
        git::export(self.root, tree)
    }
}

fn validate_revision(value: String) -> Result<String> {
    let single_revision =
        matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit());
    ensure!(
        single_revision,
        "VCS reference must resolve to one full revision ID"
    );
    Ok(value)
}

pub(super) fn paths(bytes: &[u8]) -> Result<Vec<String>> {
    let mut paths = bytes
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| Ok(String::from_utf8(name.to_vec())?))
        .collect::<Result<Vec<_>>>()?;
    paths.sort();
    paths.dedup();
    Ok(paths)
}
