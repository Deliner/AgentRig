// DECISION: D303
use crate::project_memory::SCRATCH;
use crate::system_access::fs_with_context::{self as fs, OpenOptions};
use crate::system_access::vcs::IGNORE_FILE;
use anyhow::{Result, ensure};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

pub(super) struct ScratchRule {
    file: PathBuf,
    addition: String,
}

impl ScratchRule {
    pub(super) fn read(root: &Path) -> Result<Self> {
        let rule = format!("{SCRATCH}/");
        let file = root.join(IGNORE_FILE);
        let linked =
            fs::present(fs::symlink_metadata(&file))?.is_some_and(|found| found.is_symlink());
        ensure!(
            !linked,
            "{IGNORE_FILE} is a symbolic link, which Git does not read; replace it with a file, to which init adds {rule}"
        );
        let existing = fs::present(fs::read(&file))?.unwrap_or_default();
        let lines = String::from_utf8_lossy(&existing);
        let present = lines.lines().any(|line| line == rule);
        let unfinished = !lines.is_empty() && !lines.ends_with('\n');
        let addition = match (present, unfinished) {
            (true, _) => String::new(),
            (false, true) => format!("\n{rule}\n"),
            (false, false) => format!("{rule}\n"),
        };
        Ok(Self { file, addition })
    }

    pub(super) fn added(&self) -> Option<&'static str> {
        self.changes().then_some(SCRATCH)
    }

    pub(super) fn changes(&self) -> bool {
        !self.addition.is_empty()
    }

    pub(super) fn append(&self) -> Result<()> {
        let complete = !self.changes();
        if complete {
            return Ok(());
        }
        let mut file = fs::open_with(OpenOptions::new().append(true).create(true), &self.file)?;
        Ok(file.write_all(self.addition.as_bytes())?)
    }
}
