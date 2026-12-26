use super::scratch_rule::ScratchRule;
use crate::project_setup::bundle::{self, Files, Scaffold};
use crate::project_setup::inspection;
use crate::settings_model::project_model::Config;
use crate::system_access::console;
use crate::system_access::vcs::IGNORE_FILE;
use anyhow::{Result, ensure};
use std::{
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
};

pub(super) fn run(root: &Path) -> Result<i32> {
    console::stdout(
        "AgentRig setup. Enter accepts the displayed default; 'cancel' or EOF cancels before installation.",
    );
    let Some((root, scaffold)) = selection(root)? else {
        return cancelled();
    };
    let config = &scaffold.config;
    let files = bundle::files(&scaffold)?;
    let rule = super::no_overwrite_init::prepare(&root, &scaffold, &files)?;
    console::stdout(format!(
        "Configuration for {root}:\n{config}\nFiles:\n{files}",
        root = root.display(),
        config = crate::settings_model::strict_yaml::encode(config)?,
        files = listing(&root, &scaffold, &files, &rule)
    ));
    let Some(answer) = ask("Install this environment? yes/no", "no".into())? else {
        return cancelled();
    };
    let confirmed = matches!(answer.to_ascii_lowercase().as_str(), "yes" | "y");
    if confirmed {
        let rule = super::no_overwrite_init::prepare(&root, &scaffold, &files)?;
        super::no_overwrite_init::install(&root, &scaffold, &files, &rule)?;
        console::stdout("Installed the worker environment. Authentication remains separate.");
        super::no_overwrite_init::report_lint_errors(&root, config)?;
        inspection::doctor(&crate::project_config::settings_load::load(&root)?)
    } else {
        cancelled()
    }
}

fn listing(root: &Path, scaffold: &Scaffold, files: &Files, rule: &ScratchRule) -> String {
    let clippy = scaffold
        .clippy
        .iter()
        .map(|settings| settings.path().trim_prefix(root).display().to_string());
    let ignore = rule.changes().then(|| IGNORE_FILE.to_owned());
    let links = bundle::skill_links(&scaffold.config)
        .into_iter()
        .map(|(path, target)| format!("{path} -> {}", target.display()));
    let listed: Vec<String> = files
        .keys()
        .cloned()
        .chain(clippy)
        .chain(ignore)
        .chain(links)
        .collect();
    listed.join("\n")
}

fn selection(root: &Path) -> Result<Option<(PathBuf, Scaffold)>> {
    let Some(target) = ask("Project directory", root.to_string_lossy().into_owned())? else {
        return Ok(None);
    };
    let root =
        crate::system_access::fs_with_context::resolve(&std::env::current_dir()?.join(target))?;
    ensure!(
        !root
            .join(crate::settings_model::project_model::FILE)
            .exists(),
        "project already has {}",
        crate::settings_model::project_model::FILE
    );
    let Some(mut scaffold) = project_config(&root)? else {
        return Ok(None);
    };
    let available = check_names(&scaffold.config);
    let label = format!("Checks, comma-separated: {available}");
    let Some(checks) = ask(&label, available)? else {
        return Ok(None);
    };
    select_checks(&mut scaffold.config, &checks)?;
    Ok(Some((root, scaffold)))
}

fn project_config(root: &Path) -> Result<Option<Scaffold>> {
    let mut options = bundle::options(root, &[])?;
    for (name, label) in [
        ("language", "Language: python/rust"),
        ("service", "Service directory"),
        ("skills", "Skills directory"),
        ("base", "Base branch"),
        ("prefix", "Feature branch prefix"),
        ("key", "Queue key: 2 to 10 uppercase Latin letters"),
    ] {
        let default = match name {
            "skills" => format!("{}/skills", options["service"]),
            "key" => String::new(),
            _ => options[name].clone(),
        };
        let Some(value) = ask(label, default)? else {
            return Ok(None);
        };
        options.insert(name, value);
    }
    let args: Vec<String> = options
        .iter()
        .flat_map(|(key, value)| [format!("--{key}"), value.clone()])
        .collect();
    let options = bundle::options(root, &args)?;
    let added = ScratchRule::read(root)?.added();
    Ok(Some(bundle::scaffold(root, &options, added)?))
}

fn select_checks(config: &mut Config, value: &str) -> Result<()> {
    let selected: Vec<_> = value.split(',').map(str::trim).collect();
    let unique: BTreeSet<_> = selected.iter().copied().collect();
    ensure!(unique.len() == selected.len(), "duplicate selected check");
    for name in &selected {
        ensure!(
            config.checks.iter().any(|check| check.id == *name),
            "unknown check {name}; supported: {}",
            check_names(config)
        );
    }
    config
        .checks
        .retain(|check| unique.contains(check.id.as_str()));
    Ok(())
}

fn check_names(config: &Config) -> String {
    let names: Vec<&str> = config
        .checks
        .iter()
        .map(|check| check.id.as_str())
        .collect();
    names.join(",")
}

fn ask(label: &str, default: String) -> Result<Option<String>> {
    console::prompt(format!("{label} [{default}]: "))?;
    let mut line = String::new();
    let read = io::stdin().read_line(&mut line)?;
    let cancelled = read == 0 || line.trim().eq_ignore_ascii_case("cancel");
    if cancelled {
        return Ok(None);
    }
    let answer = line.trim();
    let empty = answer.is_empty();
    Ok(Some(if empty { default } else { answer.to_owned() }))
}

fn cancelled() -> Result<i32> {
    console::stdout("Initialization cancelled; no environment installed.");
    Ok(0)
}
