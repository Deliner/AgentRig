// DECISION: D303
use crate::project_setup::bundle::scratch_rule;
use crate::system_access::fs_with_context::{self as fs, OpenOptions};
use anyhow::{Result, ensure};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

pub(super) const IGNORE_FILE: &str = ".gitignore";

pub(super) struct ScratchRule {
    file: PathBuf,
    addition: String,
}

impl ScratchRule {
    pub(super) fn missing(root: &Path) -> Result<Option<Self>> {
        let rule = scratch_rule();
        let file = root.join(IGNORE_FILE);
        let linked =
            fs::present(fs::symlink_metadata(&file))?.is_some_and(|found| found.is_symlink());
        ensure!(
            !linked,
            "{IGNORE_FILE} is a symbolic link, which Git does not read; replace it with a file, to which init adds {rule}"
        );
        let existing = fs::present(fs::read(&file))?.unwrap_or_default();
        let existing = String::from_utf8_lossy(&existing);
        let ignored = existing.lines().any(|line| line == rule);
        if ignored {
            return Ok(None);
        }
        let unfinished = !existing.is_empty() && !existing.ends_with('\n');
        let separator = if unfinished { "\n" } else { "" };
        let addition = format!("{separator}{rule}\n");
        Ok(Some(Self { file, addition }))
    }

    pub(super) fn append(&self) -> Result<()> {
        let mut file = fs::open_with(OpenOptions::new().append(true).create(true), &self.file)?;
        Ok(file.write_all(self.addition.as_bytes())?)
    }
}
