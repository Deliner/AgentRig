use super::scratch_rule::ScratchRule;
use crate::project_setup::bundle::{self, Files, Scaffold, skill_links};
use crate::project_setup::rust::clippy_settings;
use crate::settings_model::project_model::Config;
use crate::structural_lint::rule_evaluation::{self, Location};
use crate::system_access::console;
use crate::system_access::fs_with_context::{self as fs, OpenOptions, Permissions, PermissionsExt};
use crate::system_access::vcs::IGNORE_FILE;
use anyhow::{Result, ensure};
use std::{io::Write, path::Path};

const UNSHARED: [&str; 3] = [".cache/", ".claude/", ".codex/"];

pub(super) fn run(root: &Path, args: &[String]) -> Result<i32> {
    let options = bundle::options(root, args)?;
    let scaffold = bundle::scaffold(root, &options, ScratchRule::read(root)?.added())?;
    let files = bundle::files(&scaffold)?;
    let rule = prepare(root, &scaffold, &files)?;
    install(root, &scaffold, &files, &rule)?;
    console::stdout(format!(
        "Initialized {language} scaffold with runtime {version}. Run config-check and doctor; source files remain yours to create.",
        language = options["language"],
        version = crate::settings_model::project_model::VERSION
    ));
    report_lint_errors(root, &scaffold.config)?;
    Ok(0)
}
pub(super) fn report_lint_errors(root: &Path, config: &Config) -> Result<()> {
    let disabled = !config.capabilities.lint;
    if disabled {
        return Ok(());
    }
    let lint = fs::relative(root, &config.paths.lint)?;
    let errors = rule_evaluation::error_count(Location {
        root,
        config: &lint,
    })?;
    let existing = errors > 0;
    if existing {
        console::stdout(format!(
            "Lint errors in existing files: {errors}. The gate refuses a commit while lint reports an error; just lint lists them for repair."
        ));
    }
    Ok(())
}
pub(super) fn prepare(root: &Path, scaffold: &Scaffold, files: &Files) -> Result<ScratchRule> {
    let config = &scaffold.config;
    check_collisions(root, files.keys().chain(skill_links(config).keys()))?;
    check_clippy(root, scaffold)?;
    let repository = crate::system_access::vcs::Repository::discover(root)?;
    if let Some(repository) = &repository {
        let existing =
            bundle::registrable_git_hooks(repository, &config.paths.service_path("hooks"))?;
        ensure!(
            existing.is_empty(),
            "existing VCS hook registration={existing}; init will not replace it"
        );
    }
    let shared = |path: &&String| !UNSHARED.iter().any(|directory| path.starts_with(directory));
    let shared = files.keys().filter(shared).cloned();
    let stored: Vec<String> = shared.chain([IGNORE_FILE.to_owned()]).collect();
    let present = fs::present(fs::canonicalize(root))?;
    let absent = tempfile::tempdir()?;
    let rules = bundle::ignore_rules(present.as_deref().unwrap_or(absent.path()))?;
    rules.ensure_storable(&stored)?;
    validate_bundle(files)?;
    ScratchRule::read(root)
}
// DECISION: D284
fn check_clippy(root: &Path, scaffold: &Scaffold) -> Result<()> {
    let Some(planned) = &scaffold.clippy else {
        return Ok(());
    };
    let current = clippy_settings(root, &scaffold.rust.manifest)?;
    ensure!(
        current == *planned,
        "init collision: {} changed since init read it; existing files were preserved",
        planned.path().display()
    );
    Ok(())
}
fn check_collisions<'a>(root: &Path, paths: impl Iterator<Item = &'a String>) -> Result<()> {
    for path in paths {
        let resolved = fs::relative(root, path)?;
        for parent in resolved
            .ancestors()
            .skip(1)
            .take_while(|p| p.starts_with(root))
        {
            ensure!(
                !parent.exists() || parent.is_dir(),
                "init collision: {} is not a directory",
                parent.display()
            );
        }
        ensure!(
            !resolved.exists() && root.join(path).symlink_metadata().is_err(),
            "init collision: {path}; existing files were preserved"
        );
    }
    Ok(())
}
fn validate_bundle(files: &Files) -> Result<()> {
    let preview = tempfile::tempdir()?;
    let root = fs::canonicalize(preview.path())?;
    for (path, contents) in files {
        let path = fs::relative(&root, path)?;
        let parent = path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("bundle path has no parent"))?;
        fs::create_dir_all(parent)?;
        fs::write(path, contents)?;
    }
    crate::project_config::settings_load::load(&root)?;
    Ok(())
}
pub(super) fn install(
    root: &Path,
    scaffold: &Scaffold,
    files: &Files,
    rule: &ScratchRule,
) -> Result<()> {
    let config = &scaffold.config;
    fs::create_dir_all(root)?;
    rule.append()?;
    for (path, contents) in files {
        let executable = executable(config, path);
        let path = fs::relative(root, path)?;
        let parent = path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("install path has no parent"))?;
        fs::create_dir_all(parent)?;
        let mut file = fs::open_with(OpenOptions::new().write(true).create_new(true), &path)?;
        file.write_all(contents)?;
        if executable {
            fs::set_permissions(&path, Permissions::from_mode(0o755))?;
        }
    }
    link_skills(root, config)?;
    if let Some(settings) = &scaffold.clippy {
        settings.write()?;
    }
    crate::system_access::vcs::initialize(root, &config.git.base)?;
    create_directories(root, config)?;
    let repository = crate::system_access::vcs::Repository::new(root);
    bundle::register_git_hooks(&repository, &config.paths.service_path("hooks"))?;
    // DECISION: D213
    let context = crate::project_config::settings_load::load(root)?;
    crate::change_delivery::record_approval(&context, &repository)?;
    Ok(())
}
fn link_skills(root: &Path, config: &Config) -> Result<()> {
    for (path, target) in skill_links(config) {
        let link = fs::relative(root, &path)?;
        let parent = link
            .parent()
            .ok_or_else(|| anyhow::anyhow!("link path has no parent"))?;
        fs::create_dir_all(parent)?;
        fs::symlink(target.as_os_str(), &link)?;
    }
    Ok(())
}
// DECISION: D282
fn create_directories(root: &Path, config: &Config) -> Result<()> {
    fs::create_dir_all(fs::relative(root, &config.paths.runtime)?)?;
    let memory = fs::relative(root, &config.paths.memory)?;
    for directory in crate::project_memory::CARD_DIRECTORIES {
        fs::create_dir_all(memory.join(directory))?;
    }
    Ok(())
}
// DECISION: D292
fn executable(config: &Config, path: &str) -> bool {
    ["bin/", "hooks/"]
        .map(|directory| config.paths.service_path(directory))
        .iter()
        .any(|directory| path.starts_with(directory))
}
