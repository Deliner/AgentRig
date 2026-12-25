use crate::settings_model::paths::globs;
use crate::settings_model::project_model::{Check, Context};
use crate::structural_lint::targeting::file_discovery;
use anyhow::Result;
use std::path::PathBuf;

pub(super) fn files(context: &Context) -> Result<Vec<PathBuf>> {
    let excludes = vec![
        ".git".into(),
        ".git/**".into(),
        context.config.paths.runtime.clone(),
        format!("{}/**", context.config.paths.runtime),
    ];
    file_discovery::maintained_files(&context.root, &globs(&excludes)?)
}

pub(super) fn included<'a>(
    check: &Check,
    files: &'a [PathBuf],
) -> Result<impl Iterator<Item = &'a PathBuf> + use<'a>> {
    let include = globs(&check.include)?;
    Ok(files.iter().filter(move |path| include.is_match(path)))
}
