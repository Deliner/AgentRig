use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::path::Path;

pub fn remove(entry: &Path) -> Result<()> {
    let nested = fs::symlink_metadata(entry)?.is_dir();
    if nested {
        for inner in fs::read_dir(entry)? {
            remove(&inner?.path())?;
        }
        fs::remove_dir(entry)?;
    } else {
        fs::remove_file(entry)?;
    }
    Ok(())
}
