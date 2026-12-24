use super::client_protocol::{self, Tool, context, deny, paths, target, text};
use super::shell_guard;
use crate::project_config::runtime_records::mode_in;
use crate::project_config::settings_load::{self, GuardedPaths};
use crate::settings_model::diagnostics;
use crate::settings_model::project_model::{Agent, HookEvent, Mode, fixed_values};
use anyhow::Result;
use serde_json::Value;
use std::path::{Path, PathBuf};

// DECISION: D188
// DECISION: D200
pub(super) fn respond(
    root: &Path,
    agent: Agent,
    event: &Value,
    error: &anyhow::Error,
) -> Option<Value> {
    let sources = settings_load::sources(root);
    let rights = rights(root, &sources);
    let skill = diagnostics::guidance::config_skill(root, Some(agent));
    let message = message(error, &rights, skill.as_deref());
    match (
        text(event, "hook_event_name"),
        client_protocol::classify(event),
    ) {
        ("SessionStart", _) => Some(context(HookEvent::SessionStart, &message)),
        ("PreToolUse", Tool::Shell) => {
            let command = shell_guard::command(event);
            let argv = shell_guard::arguments(command).unwrap_or_default();
            let repairing = repairs(&argv);
            let words = command.and_then(|command| shell_guard::words(command).ok());
            let named = skill.and_then(|skill| target(root, event, &skill));
            let readable = [sources, named.into_iter().collect()].concat();
            let read = match words.as_deref() {
                Some([cat, files @ ..]) => cat == "cat" && within(root, event, files, &readable),
                _ => false,
            };
            (!repairing && !read).then(|| deny(&message))
        }
        ("PreToolUse", Tool::Edit) => {
            let configuration = within(root, event, &paths(event), &rights.editable);
            (!configuration).then(|| deny(&message))
        }
        ("PreToolUse", Tool::Refused) => Some(deny(&client_protocol::refusal(event))),
        _ => None,
    }
}

// DECISION: D293
fn repairs(argv: &[String]) -> bool {
    match argv {
        [_, recipe] => recipe == "config-check",
        [_, recipe, _] => recipe == "skill",
        _ => false,
    }
}

fn within(root: &Path, event: &Value, files: &[String], allowed: &[PathBuf]) -> bool {
    !files.is_empty()
        && files
            .iter()
            .all(|file| target(root, event, file).is_some_and(|file| allowed.contains(&file)))
}

// DECISION: D276
struct Rights {
    closed: Vec<PathBuf>,
    editable: Vec<PathBuf>,
    unread: Option<anyhow::Error>,
}

struct Closed {
    paths: Vec<PathBuf>,
    unread: Option<anyhow::Error>,
}

fn rights(root: &Path, sources: &[PathBuf]) -> Rights {
    let kept = closed_in_mode(root).unwrap_or_else(|error| Closed {
        paths: fixed_values().into_iter().map(PathBuf::from).collect(),
        unread: Some(error),
    });
    let sources = sources.iter().cloned();
    let (closed, editable) =
        sources.partition(|source| kept.paths.iter().any(|path| source.starts_with(path)));
    Rights {
        closed,
        editable,
        unread: kept.unread,
    }
}

// DECISION: D213
fn closed_in_mode(root: &Path) -> Result<Closed> {
    let guarded = GuardedPaths::read(root)?;
    let (mode, unread) = match mode_in(root, guarded.runtime()) {
        Ok(mode) => (mode, None),
        Err(error) => (Mode::Slave, Some(error)),
    };
    Ok(Closed {
        paths: guarded.closed(root, mode)?,
        unread,
    })
}

fn listed(paths: &[PathBuf]) -> String {
    let shown: Vec<_> = paths
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    shown.join(", ")
}

fn message(error: &anyhow::Error, rights: &Rights, named: Option<&str>) -> String {
    let editable = listed(&rights.editable);
    let protected = listed(&rights.closed);
    let skill = named.unwrap_or(diagnostics::guidance::UNNAMED_SKILL);
    let mut message = format!(
        "AgentRig configuration error: {error:#}. Until `just config-check` passes, only edits of {editable}, `cat` of these files, {protected} and {skill}, `just skill` and `just config-check` are available. ACTION: Apply {skill}: correct the reported file directly, then run `just config-check`. Agents do not change the protected {protected}; when the error lies there, ask the user to correct it."
    );
    if let Some(unread) = &rights.unread {
        message.push_str(&format!(
            " The mode counts as slave, because it could not be read: {unread:#}."
        ));
    }
    // DECISION: D293
    if let Some(skill) = named {
        let calls = [diagnostics::named_skills::SkillCall::of(skill)];
        let why = diagnostics::named_skills::explanation(
            &calls,
            diagnostics::named_skills::Force::Hint,
            "work accordingly",
        );
        message.push_str(&format!("\n\n{why}"));
    }
    message
}
