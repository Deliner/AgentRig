use crate::settings_model::paths::globs;
use crate::settings_model::project_model::Command;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context::{self as fs, PermissionsExt};
use anyhow::Result;
use std::{io::Read, path::Path};

pub(super) fn tools(context: &Context, files: &[String]) -> Result<Vec<String>> {
    let recognized = globs(&context.config.tools.recognize)?;
    let mut tools = Vec::new();
    for path in files {
        let tool = recognized.is_match(path) || executable(&context.root.join(path))?;
        tools.extend(tool.then(|| path.clone()));
    }
    Ok(tools)
}
fn executable(path: &Path) -> Result<bool> {
    let metadata = fs::present(fs::symlink_metadata(path))?;
    let Some(regular) = metadata.filter(|metadata| metadata.is_file()) else {
        return Ok(false);
    };
    let runnable = regular.permissions().mode() & 0o111 != 0;
    if runnable {
        return Ok(true);
    }
    let mut start = Vec::new();
    fs::open(path)?.take(2).read_to_end(&mut start)?;
    Ok(start == b"#!")
}
pub(super) fn location<'a>(command: &'a Command, tools: &[String]) -> Option<&'a String> {
    command
        .argv
        .iter()
        .find(|argument| tools.contains(argument))
}
