// DECISION: D271
use super::adapters;
use super::claude;
use super::contents::Files;
use crate::settings_model::project_model::Agent;
use crate::settings_model::project_model::Config;
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

const HOOKS: &str = "hooks";

pub fn outdated_registrations(context: &Context) -> Result<Files> {
    let mut outdated = Files::new();
    for agent in Agent::ALL {
        let path = settings_file(agent);
        let bytes = fs::present(fs::read(fs::relative(&context.root, path)?))?;
        let installed: Value = match bytes {
            Some(bytes) => serde_json::from_slice(&bytes).with_context(|| path.to_owned())?,
            None => json!({}),
        };
        let updated =
            registered(&context.config, agent, &installed).with_context(|| path.to_owned())?;
        let changed = updated != installed;
        if changed {
            outdated.insert(path.to_owned(), serde_json::to_vec_pretty(&updated)?);
        }
    }
    Ok(outdated)
}

pub(super) fn installed_registrations(config: &Config) -> Result<Files> {
    let mut files = Files::new();
    for agent in Agent::ALL {
        let settings = serde_json::to_vec_pretty(&supplied(config, agent))?;
        files.insert(settings_file(agent).to_owned(), settings);
    }
    Ok(files)
}

fn settings_file(agent: Agent) -> &'static str {
    match agent {
        Agent::ClaudeCode => ".claude/settings.json",
        Agent::Codex => ".codex/hooks.json",
    }
}

fn supplied(config: &Config, agent: Agent) -> Value {
    match agent {
        Agent::ClaudeCode => claude::settings(config),
        Agent::Codex => adapters::settings(config, agent),
    }
}

fn registered(config: &Config, agent: Agent, installed: &Value) -> Result<Value> {
    let mut registered = installed.clone();
    let settings = object(&mut registered)?;
    let rig = format!("{} hook ", adapters::binary(&config.paths.service));
    let mut supplied = supplied(config, agent);
    for (key, mut entries) in std::mem::take(object(&mut supplied)?) {
        let entries = std::mem::take(object(&mut entries)?);
        let target = settings.entry(key.clone()).or_insert_with(|| json!({}));
        let target = object(target).with_context(|| key.clone())?;
        let hooks = key == HOOKS;
        let choices = key == claude::ENABLED;
        if hooks {
            route(target, entries, &rig)?;
        } else if choices {
            for (name, choice) in entries {
                target.entry(name).or_insert(choice);
            }
        } else {
            target.extend(entries);
        }
    }
    Ok(registered)
}

fn object(value: &mut Value) -> Result<&mut Map<String, Value>> {
    value.as_object_mut().context("expected a JSON object")
}

fn route(
    installed: &mut Map<String, Value>,
    supplied: Map<String, Value>,
    rig: &str,
) -> Result<()> {
    let events: BTreeSet<String> = installed.keys().chain(supplied.keys()).cloned().collect();
    for event in events {
        let current = installed.get(&event).cloned().unwrap_or_else(|| json!([]));
        let Value::Array(current) = current else {
            anyhow::bail!("hooks.{event} is not a list");
        };
        let ours = supplied.get(&event).and_then(Value::as_array);
        let routes = replaced(current, ours.map_or(&[], Vec::as_slice), rig);
        let unwatched = routes.is_empty() && ours.is_none();
        if unwatched {
            installed.shift_remove(&event);
        } else {
            installed.insert(event, Value::Array(routes));
        }
    }
    Ok(())
}

fn replaced(installed: Vec<Value>, mut pending: &[Value], rig: &str) -> Vec<Value> {
    let mut routes = Vec::new();
    for mut route in installed {
        let ours = emptied(&mut route, rig);
        if ours {
            routes.extend_from_slice(std::mem::take(&mut pending));
        } else {
            routes.push(route);
        }
    }
    routes.extend_from_slice(pending);
    routes
}

fn emptied(route: &mut Value, rig: &str) -> bool {
    let Some(handlers) = route.get_mut(HOOKS).and_then(Value::as_array_mut) else {
        return false;
    };
    let before = handlers.len();
    handlers.retain(|handler| {
        handler["command"]
            .as_str()
            .is_none_or(|command| !command.contains(rig))
    });
    let removed = handlers.len() < before;
    removed && handlers.is_empty()
}
