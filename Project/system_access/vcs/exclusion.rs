use super::git;
use super::repository::{Repository, paths};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeSet,
    ffi::OsStr,
    io::Write,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;

pub const IGNORE_FILE: &str = ".gitignore";
const WORKING_FILES: [&str; 5] = [
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
    "-z",
];
const TRACKED_FILES: [&str; 3] = ["ls-files", "--cached", "-z"];
const CHECK_IGNORE: [&str; 4] = ["check-ignore", "--no-index", "--stdin", "-z"];
const DECIDING_RULES: [&str; 6] = [
    "check-ignore",
    "--no-index",
    "--verbose",
    "--non-matching",
    "--stdin",
    "-z",
];
const IGNORES_CASE: [&str; 5] = [
    "config",
    "--type=bool",
    "--default=false",
    "--get",
    "core.ignoreCase",
];

impl<'a> Repository<'a> {
    pub fn ignore_rules(&self) -> IgnoreRules<'a> {
        IgnoreRules {
            tree: self.root,
            blank: None,
            added: None,
        }
    }

    pub fn working_files(&self) -> Result<Vec<String>> {
        self.ignore_rules().files()
    }
}

#[derive(Clone, Copy)]
pub struct Directory<'a> {
    pub path: &'a Path,
    pub ignores_case: bool,
}

pub struct IgnoreRules<'a> {
    tree: &'a Path,
    blank: Option<TempDir>,
    added: Option<&'a str>,
}

impl<'a> IgnoreRules<'a> {
    pub fn without_repository(directory: Directory<'a>) -> Result<Self> {
        Ok(Self {
            tree: directory.path,
            blank: Some(blank_repository(directory)?),
            added: None,
        })
    }

    #[must_use]
    pub fn with_root_line(self, added: Option<&'a str>) -> Self {
        Self { added, ..self }
    }

    pub fn files(&self) -> Result<Vec<String>> {
        let mut files = self.listed(&WORKING_FILES)?;
        let complete = self.added.is_none();
        if complete {
            return Ok(files);
        }
        let tracked = self.listed(&TRACKED_FILES)?;
        let untracked = |file: &&String| tracked.binary_search(file).is_err();
        let parents = files
            .iter()
            .filter(untracked)
            .flat_map(|file| Path::new(file).ancestors().skip(1));
        let hidden = self.hidden_by_root_line(parents)?;
        files.retain(|file| !untracked(&file) || !lies_in(Path::new(file), &hidden));
        Ok(files)
    }

    pub fn unignored(&self, paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
        let none = paths.is_empty();
        if none {
            return Ok(Vec::new());
        }
        let names = paths.iter().map(|path| path.as_os_str().as_bytes());
        let output = ignored(self.command(&CHECK_IGNORE), &names.collect::<Vec<_>>())?;
        let hidden: BTreeSet<&[u8]> = output
            .split(|byte| *byte == 0)
            .map(|name| name.trim_prefix(b"./"))
            .collect();
        let mut visible: Vec<PathBuf> = paths
            .into_iter()
            .filter(|path| !hidden.contains(path.as_os_str().as_bytes()))
            .collect();
        let directories = visible.iter().flat_map(|path| path.ancestors());
        let hidden = self.hidden_by_root_line(directories)?;
        visible.retain(|path| !lies_in(path, &hidden));
        Ok(visible)
    }

    fn hidden_by_root_line<'p>(
        &self,
        directories: impl Iterator<Item = &'p Path>,
    ) -> Result<BTreeSet<PathBuf>> {
        let Some(name) = self.added else {
            return Ok(BTreeSet::new());
        };
        let any_case = git::finish(&mut self.command(&IGNORES_CASE))? == b"true\n";
        let named = |found: &OsStr| {
            if any_case {
                found.eq_ignore_ascii_case(name)
            } else {
                found == name
            }
        };
        let named: BTreeSet<&[u8]> = directories
            .filter(|directory| directory.file_name().is_some_and(named))
            .map(|directory| directory.as_os_str().as_bytes())
            .collect();
        let none = named.is_empty();
        if none {
            return Ok(BTreeSet::new());
        }
        let named: Vec<&[u8]> = named.into_iter().collect();
        let output = ignored(self.command(&DECIDING_RULES), &named)?;
        let fields: Vec<&[u8]> = output.split(|byte| *byte == 0).collect();
        let hidden = fields
            .as_chunks::<4>()
            .0
            .iter()
            .map(|[source, _, _, path]| {
                let [source, path] = [*source, path.trim_prefix(b"./")].map(OsStr::from_bytes);
                (Path::new(source), Path::new(path))
            })
            .filter(|(source, path)| nested_ignore_files(path).all(|file| file != *source))
            .map(|(_, path)| path.to_path_buf());
        Ok(hidden.collect())
    }

    pub fn ensure_storable(&self, paths: &[String]) -> Result<()> {
        let names: Vec<&[u8]> = paths.iter().map(String::as_bytes).collect();
        let command = self.command(&["check-ignore", "--verbose", "--stdin", "-z"]);
        let output = ignored(command, &names)?;
        let output = String::from_utf8(output)?;
        let fields: Vec<&str> = output.split('\0').collect();
        let excluded: Vec<String> = fields
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|[_, _, pattern, _]| !pattern.starts_with('!'))
            .map(|[source, line, pattern, path]| {
                let path = path.trim_prefix("./");
                format!("{path} by {pattern} ({source}:{line})")
            })
            .collect();
        ensure!(
            excluded.is_empty(),
            "Git ignores files that the project must keep in Git: {}; narrow each named rule so that it leaves them out",
            excluded.join(", ")
        );
        Ok(())
    }

    fn listed(&self, arguments: &[&str]) -> Result<Vec<String>> {
        paths(&git::finish(&mut self.command(arguments))?)
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = git::command(self.tree, arguments);
        if let Some(blank) = &self.blank {
            command
                .env("GIT_DIR", blank.path().join(".git"))
                .env("GIT_WORK_TREE", self.tree);
        }
        command
    }
}

fn lies_in(path: &Path, directories: &BTreeSet<PathBuf>) -> bool {
    path.ancestors().any(|parent| directories.contains(parent))
}

fn nested_ignore_files(path: &Path) -> impl Iterator<Item = PathBuf> {
    let parents = path.ancestors().skip(1);
    let below_root = parents.filter(|parent| !parent.as_os_str().is_empty());
    below_root.map(|parent| parent.join(IGNORE_FILE))
}

fn blank_repository(future: Directory<'_>) -> Result<TempDir> {
    let blank = tempfile::tempdir()?;
    git::run(blank.path(), &["init", "-q"])?;
    git::run(blank.path(), &["config", "core.ignoreCase", "true"])?;
    let tells_case = !future.ignores_case;
    if tells_case {
        git::run(blank.path(), &["config", "--unset", "core.ignoreCase"])?;
    }
    Ok(blank)
}

fn ignored(mut command: Command, names: &[&[u8]]) -> Result<Vec<u8>> {
    let input: Vec<u8> = names
        .iter()
        .flat_map(|name| [&b"./"[..], name, &[0]].concat())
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
