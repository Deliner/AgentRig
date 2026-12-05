use super::git;
use super::repository::Repository;
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeSet, io::Write, path::PathBuf, process::Stdio};

impl Repository<'_> {
    pub fn unignored(&self, paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
        let none = paths.is_empty();
        if none {
            return Ok(Vec::new());
        }
        let mut input = Vec::new();
        for path in &paths {
            let name = path.to_str().context("VCS directory path must be UTF-8")?;
            input.extend(name.as_bytes());
            input.push(0);
        }
        let output = ignored(self, &input)?;
        let hidden: BTreeSet<&[u8]> = output.split(|byte| *byte == 0).collect();
        let visible = paths
            .into_iter()
            .filter(|path| !hidden.contains(path.as_os_str().as_encoded_bytes()));
        Ok(visible.collect())
    }
}

fn ignored(repository: &Repository<'_>, input: &[u8]) -> Result<Vec<u8>> {
    let arguments = ["check-ignore", "--no-index", "--stdin", "-z"];
    let mut child = git::command(repository.root, &arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut feed = child
        .stdin
        .take()
        .context("git check-ignore has no input")?;
    let (written, output) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || feed.write_all(input));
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
