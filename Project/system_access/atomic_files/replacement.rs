use crate::system_access::fs_with_context::{self as fs, Permissions};
use anyhow::Result;
use std::io::Write as _;
use std::path::Path;
use tempfile::NamedTempFile;

pub fn replace(path: &Path, content: &[u8]) -> Result<()> {
    persist(written(path, content)?, path)
}

pub(super) fn replace_with_permissions(
    path: &Path,
    content: &[u8],
    permissions: Permissions,
) -> Result<()> {
    let temporary = written(path, content)?;
    fs::set_permissions(temporary.path(), permissions)?;
    persist(temporary, path)
}

fn written(path: &Path, content: &[u8]) -> Result<NamedTempFile> {
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("a replaced file needs a parent"))?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.as_file_mut().write_all(content)?;
    Ok(temporary)
}

fn persist(temporary: NamedTempFile, path: &Path) -> Result<()> {
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    Ok(())
}
