// DECISION: D254
use crate::shared::fs_with_context as fs;
use crate::shared::project_model::Command;
use crate::shared::project_model::Context;
use anyhow::{Context as _, Result};
use std::path::{Path, PathBuf};

// DECISION: D268
pub(super) fn allowed(context: &Context, name: &str, command: &Command) -> Result<Vec<PathBuf>> {
    command
        .writes
        .iter()
        .map(|entry| {
            let path = fs::granted(&context.root, entry)?;
            let exists = fs::try_exists(&path)?;
            let missing = !exists;
            if missing {
                fs::create_dir_all(&path)?;
            }
            Ok(path)
        })
        .collect::<Result<_>>()
        .with_context(|| format!("{name} is not run: its writes cannot be prepared"))
}

// DECISION: D196
const PATH_PROGRAMS: [&str; 6] = ["mkdir", "cp", "mv", "rm", "touch", "chmod"];

pub fn declared_writes(context: &Context, command: &Command, argv: &[String]) -> Vec<PathBuf> {
    let read_only = command.access.read_only();
    if read_only {
        return Vec::new();
    }
    // DECISION: D268
    let listed = command.writes.iter().filter_map(|entry| {
        let path = fs::granted(&context.root, entry).ok()?;
        path.strip_prefix(&context.root).ok().map(Path::to_owned)
    });
    let named = operand_paths(argv);
    let named = named
        .iter()
        .filter_map(|path| fs::rooted(&context.root, path));
    listed.chain(named).collect()
}
// DECISION: D196
fn operand_paths(argv: &[String]) -> Vec<String> {
    let Some((program, words)) = argv.split_first() else {
        return Vec::new();
    };
    let other_program = !PATH_PROGRAMS.contains(&program.as_str());
    if other_program {
        return Vec::new();
    }
    operands(words).unwrap_or_default()
}
fn operands(words: &[String]) -> Option<Vec<String>> {
    let mut operands = Vec::new();
    let mut options = true;
    for word in words {
        let separator = options && word == "--";
        let option = options && word.starts_with('-');
        if separator {
            options = false;
        } else if option {
            let carries_value = word.contains(['=', '/']);
            if carries_value {
                return None;
            }
        } else {
            operands.push(word.clone());
        }
    }
    Some(operands)
}
