use crate::project_config::Context;
use crate::shared::fs_with_context as fs;
use anyhow::Result;
use std::path::PathBuf;

pub(super) fn mirror(context: &Context) -> Result<PathBuf> {
    Ok(fs::relative(&context.root, &context.config.paths.runtime)?.join("proposal"))
}
