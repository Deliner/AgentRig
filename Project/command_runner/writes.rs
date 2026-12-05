// DECISION: D254
use crate::shared::fs_with_context::rooted;
use crate::shared::project_model::Command;
use crate::shared::project_model::Context;
use std::path::PathBuf;

// DECISION: D196
const PATH_PROGRAMS: [&str; 6] = ["mkdir", "cp", "mv", "rm", "touch", "chmod"];

pub fn declared_writes(context: &Context, command: &Command, argv: &[String]) -> Vec<PathBuf> {
    let read_only = command.access.read_only();
    if read_only {
        return Vec::new();
    }
    let listed = command.writes.iter().cloned();
    let named = listed.chain(operand_paths(argv));
    named
        .filter_map(|path| rooted(&context.root, &path))
        .collect()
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
