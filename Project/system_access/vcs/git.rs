use super::tree_entry::{Entry, FileKind, Replaced};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

#[derive(Clone, Copy)]
pub struct Revisions<'a> {
    pub from: &'a str,
    pub to: &'a str,
}

#[derive(Clone, Copy)]
pub struct Replay<'a> {
    pub revision: &'a str,
    pub onto: &'a str,
}

#[derive(Clone, Copy)]
pub struct Staging<'a> {
    pub stored: &'a [String],
    pub hashed: &'a [String],
}

pub fn context_text(root: &Path, args: &[&str]) -> Result<String> {
    let output = program().args(args).current_dir(root).output()?;
    let failed = !output.status.success();
    if failed {
        bail!("{}", String::from_utf8_lossy(&output.stderr));
    }
    Ok(String::from_utf8(output.stdout)?.trim().into())
}

pub fn branch_name(value: &str) -> bool {
    let reserved = value.is_empty() || value == "HEAD" || value.starts_with('-');
    let malformed = value.ends_with('.') || value.contains("..") || value.contains("@{");
    let forbidden_byte = value
        .bytes()
        .any(|byte| byte <= 32 || byte == 127 || b"~^:?*[\\".contains(&byte));
    let valid_parts = value
        .split('/')
        .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"));
    let rejected = reserved || malformed || forbidden_byte;
    !rejected && valid_parts
}

fn program() -> Command {
    static GIT: OnceLock<PathBuf> = OnceLock::new();
    Command::new(GIT.get_or_init(|| exec_path_git().unwrap_or_else(|| PathBuf::from("git"))))
}

fn exec_path_git() -> Option<PathBuf> {
    let output = Command::new("git").arg("--exec-path").output().ok()?;
    let failed = !output.status.success();
    if failed {
        return None;
    }
    let git = Path::new(String::from_utf8(output.stdout).ok()?.trim()).join("git");
    git.is_file().then_some(git)
}

pub(super) fn command(root: &Path, args: &[&str]) -> Command {
    let mut command = program();
    command
        .current_dir(root)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .args(args);
    command
}

pub fn run(root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    finish(&mut command(root, args))
}

fn finish(command: &mut Command) -> Result<Vec<u8>> {
    let output = command.output()?;
    ensure!(
        output.status.success(),
        "git failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

pub(super) fn ancestor(root: &Path, revisions: Revisions<'_>) -> Result<bool> {
    let arguments = ["merge-base", "--is-ancestor", revisions.from, revisions.to];
    let status = command(root, &arguments).status()?;
    ensure!(
        matches!(status.code(), Some(0 | 1)),
        "cannot inspect Git ancestry"
    );
    Ok(status.success())
}

pub(super) fn replayed(root: &Path, replay: Replay<'_>) -> Result<String> {
    let Replay { revision, onto } = replay;
    let arguments = [
        "merge-tree",
        "--write-tree",
        "--no-messages",
        revision,
        onto,
    ];
    let output = command(root, &arguments).output()?;
    ensure!(
        matches!(output.status.code(), Some(0 | 1)),
        "cannot replay {revision} onto {onto}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout)?;
    let tree = text
        .lines()
        .next()
        .context("git merge-tree wrote no tree")?;
    Ok(tree.into())
}

pub(super) fn fork(root: &Path, revisions: Revisions<'_>) -> Result<Option<String>> {
    let Revisions {
        from: base,
        to: tip,
    } = revisions;
    let branch = format!("refs/heads/{base}");
    let known = command(root, &["rev-parse", "--verify", "--quiet", &branch]).output()?;
    let absent = known.status.code() == Some(1);
    if absent {
        return Ok(None);
    }
    ensure!(known.status.success(), "cannot read the base branch {base}");
    let output = command(root, &["merge-base", &branch, tip]).output()?;
    let unrelated = output.status.code() == Some(1);
    if unrelated {
        return Ok(None);
    }
    ensure!(
        output.status.success(),
        "cannot find where {tip} forks from {base}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(Some(String::from_utf8(output.stdout)?.trim().into()))
}

pub(super) fn head(root: &Path) -> Result<Option<String>> {
    let output = command(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).output()?;
    let unborn = output.status.code() == Some(1);
    if unborn {
        return Ok(None);
    }
    ensure!(
        output.status.success(),
        "cannot read Git HEAD: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(Some(String::from_utf8(output.stdout)?.trim().into()))
}

pub(super) fn resolve(root: &Path, reference: &str) -> Result<String> {
    let bytes = run(
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{reference}^{{commit}}"),
        ],
    )?;
    Ok(String::from_utf8(bytes)?.trim().into())
}

pub(super) fn working_files(root: &Path) -> Result<Vec<u8>> {
    run(
        root,
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ],
    )
}

pub(super) fn parents(root: &Path, revision: &str) -> Result<Vec<String>> {
    let bytes = run(root, &["rev-list", "--parents", "-n", "1", revision, "--"])?;
    Ok(String::from_utf8(bytes)?
        .split_whitespace()
        .skip(1)
        .map(str::to_owned)
        .collect())
}

pub(super) fn commit_context(root: &Path) -> Result<(String, bool)> {
    let branch = String::from_utf8(run(root, &["branch", "--show-current"])?)?;
    let merge = String::from_utf8(run(root, &["rev-parse", "--git-path", "MERGE_HEAD"])?)?;
    Ok((branch.trim().into(), root.join(merge.trim()).exists()))
}

pub(super) fn staged_files(root: &Path) -> Result<Vec<u8>> {
    run(root, &["ls-files", "--cached", "-z"])
}

pub(super) fn index_entries(root: &Path) -> Result<Vec<u8>> {
    run(root, &["ls-files", "--stage", "-z"])
}

pub(super) fn staged_tree(root: &Path) -> Result<String> {
    let tree = String::from_utf8(run(root, &["write-tree"])?)?;
    Ok(tree.trim().into())
}

pub(super) fn export(root: &Path, tree: &str) -> Result<tempfile::TempDir> {
    let export = tempfile::tempdir()?;
    let directory = tempfile::tempdir()?;
    let index = directory.path().join("index");
    let run = |args: &[&str]| {
        let mut command = command(root, args);
        command.env("GIT_INDEX_FILE", &index);
        finish(command.env("GIT_WORK_TREE", export.path()))
    };
    run(&["read-tree", tree])?;
    run(&["checkout-index", "--all"])?;
    Ok(export)
}

pub(super) struct Exported<'a> {
    pub repository: &'a Path,
    pub directory: &'a Path,
}

pub(super) fn exported_files(exported: Exported<'_>) -> Result<Vec<u8>> {
    let directory = tempfile::tempdir()?;
    let empty_index = directory.path().join("index");
    let listing = ["ls-files", "--others", "--exclude-standard", "-z"];
    let mut command = command(exported.repository, &listing);
    command.env("GIT_INDEX_FILE", &empty_index);
    finish(command.env("GIT_WORK_TREE", exported.directory))
}

pub(super) fn changes(root: &Path, revisions: Revisions<'_>) -> Result<Vec<u8>> {
    run(
        root,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--ignore-submodules=none",
            "--name-only",
            "-z",
            revisions.from,
            revisions.to,
            "--",
        ],
    )
}

pub(super) fn tree(root: &Path, revision: &str) -> Result<BTreeMap<String, Entry>> {
    let bytes = run(root, &["ls-tree", "-rz", "--full-tree", revision])?;
    let mut entries = BTreeMap::new();
    for record in records(&bytes) {
        let ([mode, _, object], path) = record?;
        let kind = kind(mode)?;
        let object: String = object.into();
        entries.insert(path.into(), Entry { kind, object });
    }
    Ok(entries)
}

#[derive(Clone, Copy)]
pub struct PathHistory<'a> {
    pub path: &'a str,
    pub since: Option<&'a str>,
    pub until: &'a str,
}

pub(super) fn path_changes(root: &Path, history: PathHistory<'_>) -> Result<Vec<Replaced>> {
    let mut changes = Vec::new();
    for commit in changing_commits(root, history)?.lines() {
        let arguments = [
            "--literal-pathspecs",
            "diff-tree",
            "-r",
            "--root",
            "--raw",
            "--no-abbrev",
            "-z",
            "--no-commit-id",
            "--no-renames",
            "--ignore-submodules=none",
            commit,
            "--",
            history.path,
        ];
        changes.extend(raw_change(&run(root, &arguments)?, history.path)?);
    }
    Ok(changes)
}

fn changing_commits(root: &Path, history: PathHistory<'_>) -> Result<String> {
    let excluded = history.since.map(|since| format!("^{since}"));
    let mut arguments = vec![
        "--literal-pathspecs",
        "rev-list",
        "--no-merges",
        "--full-history",
        "--topo-order",
        "--reverse",
        "--ignore-missing",
        history.until,
    ];
    arguments.extend(excluded.as_deref());
    arguments.extend(["--", history.path]);
    Ok(String::from_utf8(run(root, &arguments)?)?)
}

fn raw_change(bytes: &[u8], path: &str) -> Result<Option<Replaced>> {
    let mut fields = bytes.split(|byte| *byte == 0).filter(|f| !f.is_empty());
    while let Some(header) = fields.next() {
        let named = fields.next() == Some(path.as_bytes());
        if named {
            return replaced(std::str::from_utf8(header)?).map(Some);
        }
    }
    Ok(None)
}

fn replaced(header: &str) -> Result<Replaced> {
    let fields: Vec<&str> = header.trim_prefix(':').split(' ').collect();
    let &[from_mode, to_mode, from, to, _] = fields.as_slice() else {
        bail!("invalid Git change: {header}");
    };
    Ok(Replaced {
        before: changed_side([from_mode, from])?,
        after: changed_side([to_mode, to])?,
    })
}

fn changed_side([mode, object]: [&str; 2]) -> Result<Option<Entry>> {
    let absent = mode == "000000";
    if absent {
        return Ok(None);
    }
    Ok(Some(Entry {
        kind: kind(mode)?,
        object: object.into(),
    }))
}

pub(super) fn index(root: &Path) -> Result<BTreeMap<String, Entry>> {
    staged(&index_entries(root)?)
}

// DECISION: D213
pub(super) fn stageable(root: &Path, staging: Staging<'_>) -> Result<BTreeMap<String, Entry>> {
    let directory = tempfile::tempdir()?;
    let index = directory.path().join("index");
    let run = |args: &[&str]| finish(command(root, args).env("GIT_INDEX_FILE", &index));
    if let Some(head) = head(root)? {
        run(&["read-tree", &head])?;
    }
    let store = ["update-index", "--add", "--remove", "--"];
    let hash = ["update-index", "--add", "--remove", "--info-only", "--"];
    let updates = [(&store[..], staging.stored), (&hash[..], staging.hashed)];
    for (command, paths) in updates.into_iter().filter(|(_, paths)| !paths.is_empty()) {
        let mut update = command.to_vec();
        update.extend(paths.iter().map(String::as_str));
        run(&update)?;
    }
    staged(&run(&["ls-files", "--stage", "-z"])?)
}

fn staged(bytes: &[u8]) -> Result<BTreeMap<String, Entry>> {
    let mut entries = BTreeMap::new();
    for record in records(bytes) {
        let ([mode, object, stage], path) = record?;
        let merged = stage == "0";
        if merged {
            let kind = kind(mode)?;
            let object: String = object.into();
            entries.insert(path.into(), Entry { kind, object });
        }
    }
    Ok(entries)
}

fn records(bytes: &[u8]) -> impl Iterator<Item = Result<([&str; 3], &str)>> {
    let records = bytes.split(|byte| *byte == 0).filter(|r| !r.is_empty());
    records.map(|record| {
        let (header, path) = std::str::from_utf8(record)?
            .split_once('\t')
            .context("invalid Git entry")?;
        let fields: Vec<_> = header.split_whitespace().collect();
        let fields: [&str; 3] = fields.try_into().ok().context("invalid Git entry")?;
        Ok((fields, path))
    })
}

fn kind(mode: &str) -> Result<FileKind> {
    Ok(match mode {
        "100644" => FileKind::File,
        "100755" => FileKind::Executable,
        "120000" => FileKind::Symlink,
        "160000" => FileKind::Submodule,
        _ => bail!("unsupported Git entry mode: {mode}"),
    })
}
