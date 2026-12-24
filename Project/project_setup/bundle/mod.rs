mod adapters;
mod assets;
mod claude;
mod contents;
mod git_hooks;
mod lint;
mod project_files;
mod recipes;
mod registrations;
mod runtime;
mod settings;
mod skills;
mod template;
use crate::project_setup::rust::Version;
use crate::shared::project_model::Config;
pub use adapters::{hooks_registered, vcs_hooks};
use anyhow::{Result, ensure};
pub use claude::{mod_files, registration as claude_registration};
pub use contents::{Files, Links, skill_links};
pub use git_hooks::{register as register_git_hooks, registrable as registrable_git_hooks};
pub use recipes::justfiles;
pub use registrations::outdated_registrations;
pub use runtime::{add as runtime_add, storable as runtime_storable};
pub use settings::outdated_settings;
use std::path::PathBuf;
pub use template::{Scaffold, options, scaffold};

pub fn files(scaffold: &Scaffold) -> Result<Files> {
    let config = &scaffold.config;
    let mut files = guidance(config);
    let rust_project = scaffold.clippy.is_some();
    if rust_project {
        add_rust_capabilities(&mut files)?;
    }
    for file in crate::project_config::settings_load::files(config)? {
        files.insert(file.path, file.source.into_bytes());
    }
    for (name, source) in assets::memory()? {
        files.insert(
            format!("{}/{name}.md", config.paths.memory),
            source.into_bytes(),
        );
    }
    add_runtime(&mut files, config)?;
    add_policy(&mut files, scaffold)?;
    Ok(files)
}

pub fn skill_files(config: &Config) -> Files {
    skills::bodies()
        .into_iter()
        .map(|(name, source)| {
            (
                format!("{}/{name}/SKILL.md", config.paths.skills),
                source.into_bytes(),
            )
        })
        .collect()
}
fn guidance(config: &Config) -> Files {
    let mut files = skill_files(config);
    files.insert(
        "AGENTS.md".into(),
        assets::instructions(config).into_bytes(),
    );
    files
}
// DECISION: D175
fn add_rust_capabilities(files: &mut Files) -> Result<()> {
    let capabilities = Version::rig()?.capabilities();
    let instructions = files.entry("AGENTS.md".into()).or_default();
    instructions.push(b'\n');
    instructions.extend_from_slice(capabilities.as_bytes());
    Ok(())
}
fn add_policy(files: &mut Files, scaffold: &Scaffold) -> Result<()> {
    let config = &scaffold.config;
    // DECISION: D198
    let rust_project = scaffold.clippy.is_some();
    let language = if rust_project { "rust" } else { "python" };
    if config.capabilities.lint {
        let installed: Vec<PathBuf> = files.keys().map(PathBuf::from).collect();
        files.insert(
            config.paths.lint.clone(),
            lint::template(scaffold, language, installed)?.into_bytes(),
        );
    }
    if let Some(path) = &config.hooks.reminder {
        files.insert(
            path.clone(),
            include_bytes!(
                "../../shared/skills/discipline/complexity-discipline/context-reminder.json"
            )
            .to_vec(),
        );
    }
    Ok(())
}
fn add_runtime(files: &mut Files, config: &Config) -> Result<()> {
    let generated = adapters::generated(config)?;
    // DECISION: D189
    files.insert(
        format!("{}/.gitignore", project_files::CACHE),
        b"*\n".to_vec(),
    );
    files.extend(runtime::files(config)?);
    for justfile in recipes::justfiles(config)? {
        files.insert(justfile.path, justfile.source.into_bytes());
    }
    client_files(files, config)?;
    for (path, contents) in generated {
        ensure!(
            !files.contains_key(&path),
            "generated VCS file conflicts with another resource: {path}"
        );
        files.insert(path, contents.into_bytes());
    }
    Ok(())
}
// DECISION: D188
fn client_files(files: &mut Files, config: &Config) -> Result<()> {
    files.insert(
        ".codex/config.toml".into(),
        adapters::CODEX_CONFIG.as_bytes().to_vec(),
    );
    files.extend(registrations::installed_registrations(config)?);
    claude::bundle(files, config)
}
