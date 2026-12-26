use super::git;
use super::repository::{Repository, paths};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeSet,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;

impl Repository<'_> {
    pub fn unignored(&self, paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
        let none = paths.is_empty();
        if none {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        for path in &paths {
            names.push(path.to_str().context("VCS directory path must be UTF-8")?);
        }
        let arguments = ["check-ignore", "--no-index", "--stdin", "-z"];
        let output = ignored(git::command(self.root, &arguments), &names)?;
        let hidden: BTreeSet<&[u8]> = output.split(|byte| *byte == 0).collect();
        let visible = paths
            .into_iter()
            .filter(|path| !hidden.contains(path.as_os_str().as_encoded_bytes()));
        Ok(visible.collect())
    }
}

pub fn ensure_storable(root: Option<&Path>, paths: &[String]) -> Result<()> {
    let names: Vec<&str> = paths.iter().map(String::as_str).collect();
    let arguments = ["check-ignore", "--verbose", "--stdin", "-z"];
    let versioned = root.map(Repository::discover).transpose()?.flatten();
    let output = if let Some(repository) = versioned {
        ignored(repository.command(&arguments), &names)?
    } else {
        let blank = tempfile::tempdir()?;
        let tree = root.unwrap_or(blank.path());
        ignored(unversioned(tree, &blank, &arguments)?, &names)?
    };
    let output = String::from_utf8(output)?;
    let fields: Vec<&str> = output.split('\0').collect();
    let excluded: Vec<String> = fields
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|[_, _, pattern, _]| !pattern.starts_with('!'))
        .map(|[source, line, pattern, path]| format!("{path} by {pattern} ({source}:{line})"))
        .collect();
    ensure!(
        excluded.is_empty(),
        "Git ignores files that the project must keep in Git: {}; narrow each named rule so that it leaves them out",
        excluded.join(", ")
    );
    Ok(())
}

pub fn newly_hidden(root: &Path, rule: &str) -> Result<Vec<String>> {
    let exclude = format!("--exclude={rule}");
    let arguments = [
        "ls-files",
        "-z",
        "--others",
        "--ignored",
        "--directory",
        &exclude,
    ];
    let output = if let Some(repository) = Repository::discover(root)? {
        repository.run(&arguments)?
    } else {
        let blank = tempfile::tempdir()?;
        git::finish(&mut unversioned(root, &blank, &arguments)?)?
    };
    let named = paths(&output)?;
    let holds_another = |path: &String| {
        named
            .iter()
            .any(|other| other != path && other.starts_with(path))
    };
    let hidden = named.iter().filter(|path| !holds_another(path));
    Ok(hidden.cloned().collect())
}

fn unversioned(tree: &Path, blank: &TempDir, arguments: &[&str]) -> Result<Command> {
    git::run(blank.path(), &["init", "-q"])?;
    let mut command = git::command(tree, arguments);
    command
        .env("GIT_DIR", blank.path().join(".git"))
        .env("GIT_WORK_TREE", tree);
    Ok(command)
}

fn ignored(mut command: Command, names: &[&str]) -> Result<Vec<u8>> {
    let input: Vec<u8> = names
        .iter()
        .flat_map(|name| name.bytes().chain([0]))
        .collect();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut feed = child
        .stdin
        .take()
        .context("git check-ignore has no input")?;
    let (written, output) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || feed.write_all(&input));
        let output = child.wait_with_output();
        (writer.join(), output)
    });
    let output = output?;
    ensure!(
        matches!(output.status.code(), Some(0 | 1)),
        "cannot inspect Git directory exclusion: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    written
        .map_err(|panic| anyhow::anyhow!("writing Git directory paths panicked: {panic:?}"))??;
    Ok(output.stdout)
}
