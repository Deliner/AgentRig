use crate::project_config::{self, Config};
use crate::project_setup::bundle::{self, Files, Scaffold, skill_links};
use crate::shared::console;
use crate::shared::fs_with_context::{self as fs, OpenOptions, Permissions, PermissionsExt};
use crate::structural_lint::Location;
use anyhow::{Result, ensure};
use std::{io::Write, path::Path};

pub(super) fn run(root: &Path, args: &[String]) -> Result<i32> {
    let options = bundle::options(root, args)?;
    let scaffold = bundle::scaffold(root, &options)?;
    let files = bundle::files(&scaffold)?;
    prepare(root, &scaffold.config, &files)?;
    install(root, &scaffold, &files)?;
    console::stdout(format!(
        "Initialized {language} scaffold with runtime {version}. Run config-check and doctor; source files remain yours to create.",
        language = options["language"],
        version = project_config::VERSION
    ));
    report_lint_errors(root, &scaffold.config)?;
    Ok(0)
}
// DECISION: D235
pub(super) fn report_lint_errors(root: &Path, config: &Config) -> Result<()> {
    let disabled = !config.capabilities.lint;
    if disabled {
        return Ok(());
    }
    let lint = project_config::relative(root, &config.paths.lint)?;
    let errors = crate::structural_lint::error_count(Location {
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
pub(super) fn prepare(root: &Path, config: &Config, files: &Files) -> Result<()> {
    check_collisions(root, files.keys().chain(skill_links(config).keys()))?;
    let repository = crate::shared::vcs::Repository::discover(root)?;
    if let Some(repository) = &repository {
        let existing = repository.compatible_registration(&config.paths.service_path("hooks"))?;
        ensure!(
            existing.is_empty(),
            "existing VCS hook registration={existing}; init will not replace it"
        );
    }
    validate_bundle(files)
}
fn check_collisions<'a>(root: &Path, paths: impl Iterator<Item = &'a String>) -> Result<()> {
    for path in paths {
        let resolved = project_config::relative(root, path)?;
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
        let path = project_config::relative(&root, path)?;
        let parent = path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("bundle path has no parent"))?;
        fs::create_dir_all(parent)?;
        fs::write(path, contents)?;
    }
    project_config::Context::load(&root)?;
    Ok(())
}
pub(super) fn install(root: &Path, scaffold: &Scaffold, files: &Files) -> Result<()> {
    let config = &scaffold.config;
    fs::create_dir_all(root)?;
    for (path, contents) in files {
        let executable = executable(config, path);
        let path = project_config::relative(root, path)?;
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
    for (path, target) in skill_links(config) {
        let link = project_config::relative(root, &path)?;
        let parent = link
            .parent()
            .ok_or_else(|| anyhow::anyhow!("link path has no parent"))?;
        fs::create_dir_all(parent)?;
        fs::symlink(target.as_os_str(), &link)?;
    }
    if let Some(settings) = &scaffold.clippy {
        settings.write()?;
    }
    crate::shared::vcs::initialize(root, &config.git.base)?;
    create_directories(root, config)?;
    let repository = crate::shared::vcs::Repository::new(root);
    repository.register_hooks(&config.paths.service_path("hooks"))?;
    // DECISION: D213
    let context = project_config::Context::load(root)?;
    crate::change_delivery::record_approval(&context, &repository)?;
    Ok(())
}
// DECISION: D242
fn create_directories(root: &Path, config: &Config) -> Result<()> {
    fs::create_dir_all(project_config::relative(root, &config.paths.runtime)?)?;
    let memory = project_config::relative(root, &config.paths.memory)?;
    for directory in crate::project_memory::CARD_DIRECTORIES {
        fs::create_dir_all(memory.join(directory))?;
    }
    Ok(())
}
// DECISION: D231
fn executable(config: &Config, path: &str) -> bool {
    ["bin/", "hooks/"]
        .map(|directory| config.paths.service_path(directory))
        .iter()
        .any(|directory| path.starts_with(directory))
}
