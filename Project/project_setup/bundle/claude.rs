use super::adapters;
use super::contents::Files;
use crate::change_delivery::SUMMARY_RULE;
use crate::settings_model::project_model::Agent;
use crate::settings_model::project_model::Config;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result};
use serde_json::{Value, json};

// DECISION: D292
const MARKETPLACE: &str = "agentrig";
pub(super) const ENABLED: &str = "enabledPlugins";
const MODS: [(&str, &str); 4] = [
    (
        ".claude-plugin/marketplace.json",
        include_str!("../mods/.claude-plugin/marketplace.json"),
    ),
    (
        "self-compact/.claude-plugin/plugin.json",
        include_str!("../mods/self-compact/.claude-plugin/plugin.json"),
    ),
    (
        "self-compact/hooks/hooks.json",
        include_str!("../mods/self-compact/hooks/hooks.json"),
    ),
    (
        "self-compact/hooks/register.ts",
        include_str!("../mods/self-compact/hooks/register.ts"),
    ),
];

pub(super) fn bundle(files: &mut Files, config: &Config) -> Result<()> {
    // DECISION: D195
    let instructions = files
        .get("AGENTS.md")
        .context("CLAUDE.md copies AGENTS.md, which the bundle lacks")?
        .clone();
    files.insert("CLAUDE.md".into(), instructions);
    files.extend(mod_files(config));
    Ok(())
}

// DECISION: D277
pub fn mod_files(config: &Config) -> Files {
    let directory = config.paths.service_path("mods");
    let rule = format!(
        "export const SUMMARY_RULE = {}\n",
        json!(SUMMARY_RULE.trim_end())
    );
    MODS.into_iter()
        .chain([("self-compact/hooks/summary-rule.ts", rule.as_str())])
        .map(|(path, source)| (format!("{directory}/{path}"), source.as_bytes().to_vec()))
        .collect()
}

// DECISION: D292
pub(super) fn settings(config: &Config) -> Value {
    let mut settings = adapters::settings(config, Agent::ClaudeCode);
    let directory = config.paths.service_path("mods");
    settings["extraKnownMarketplaces"][MARKETPLACE] =
        json!({"source": {"source": "directory", "path": directory}});
    settings[ENABLED][format!("self-compact@{MARKETPLACE}")] = json!(true);
    settings
}

fn runs_hooks(settings: &Value) -> bool {
    let disabled = settings.get("disableAllHooks");
    disabled.is_none_or(|value| value == false)
}

fn personal_settings_run_hooks(context: &Context) -> bool {
    let personal = fs::read(context.root.join(".claude/settings.local.json"));
    fs::present(personal).is_ok_and(|bytes| {
        bytes.is_none_or(|bytes| {
            serde_json::from_slice::<Value>(&bytes).is_ok_and(|settings| runs_hooks(&settings))
        })
    })
}

pub fn registration(context: &Context) -> bool {
    let settings = fs::read(context.root.join(".claude/settings.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let enabled = settings.as_ref().is_some_and(runs_hooks);
    let registered = enabled
        && personal_settings_run_hooks(context)
        && adapters::hooks_registered(&context.config, settings.as_ref(), Agent::ClaudeCode);
    console::stdout(format!(
        "Claude Code registration: {}",
        if registered {
            "registered"
        } else {
            "MISSING OR CHANGED; inspect .claude/settings.json and .claude/settings.local.json"
        }
    ));
    registered
}
