use crate::system_access::fs_with_context::{self as fs, PermissionsExt};
use crate::system_access::vcs::Repository;
use anyhow::{Result, ensure};

pub fn registrable(repository: &Repository<'_>, directory: &str) -> Result<String> {
    let current = repository.compatible_registration(directory)?;
    let unregistered = current.is_empty();
    if unregistered {
        ensure_no_active_hooks(repository, directory)?;
    }
    Ok(current)
}

pub fn register(repository: &Repository<'_>, directory: &str) -> Result<()> {
    let missing = registrable(repository, directory)?.is_empty();
    if missing {
        repository.register_hooks(directory)?;
    }
    Ok(())
}

fn ensure_no_active_hooks(repository: &Repository<'_>, directory: &str) -> Result<()> {
    let Some(entries) = fs::present(fs::read_dir(repository.hooks_directory()?))? else {
        return Ok(());
    };
    let mut active = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let sample = path.extension().is_some_and(|suffix| suffix == "sample");
        let runs = fs::present(fs::metadata(&path))?
            .is_some_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0);
        let hook = runs && !sample;
        if hook {
            active.push(path.display().to_string());
        }
    }
    active.sort();
    ensure!(
        active.is_empty(),
        "setup conflict: core.hooksPath={directory} would disable the Git hooks {hooks}; move each of them out of that directory and run its work from a check in .agentrig/checks.yaml",
        hooks = active.join(", ")
    );
    Ok(())
}
