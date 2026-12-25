// DECISION: D303
use crate::project_memory::SCRATCH;
use crate::system_access::fs_with_context::{self as fs, OpenOptions};
use anyhow::Result;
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
        let rule = format!("{SCRATCH}/");
        let file = fs::relative(root, IGNORE_FILE)?;
        let existing = fs::present(fs::read_to_string(&file))?.unwrap_or_default();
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
