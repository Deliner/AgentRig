use super::config_files::path_settings;
use crate::settings_model::project_model::{
    FILE, Located, Mode, Paths, enforced_values, kept_values,
};
use crate::settings_model::strict_yaml;
use crate::system_access::fs_with_context::{self as fs, Trace};
use crate::system_access::vcs::Repository;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

// DECISION: D276
pub struct GuardedPaths {
    current: Paths,
    committed: Paths,
}
impl GuardedPaths {
    pub fn read(root: &Path) -> Result<Self> {
        let current = path_settings(root)?;
        let committed = committed_paths(root, &current)?;
        Ok(Self { current, committed })
    }
    pub fn runtime(&self) -> &str {
        &self.committed.runtime
    }
    pub fn closed(&self, root: &Path, mode: Mode) -> Result<Vec<PathBuf>> {
        let values: fn(&Paths) -> Vec<String> = match mode {
            Mode::Master => kept_values,
            Mode::Slave => enforced_values,
        };
        let mut closed = Vec::new();
        for value in [&self.current, &self.committed]
            .into_iter()
            .flat_map(values)
        {
            closed.extend(inside(root, &value)?.paths());
        }
        Ok(closed)
    }
}

pub(super) fn committed_paths(root: &Path, current: &Paths) -> Result<Paths> {
    let Some(repository) = Repository::discover(root)? else {
        return Ok(current.clone());
    };
    let Some(source) = repository.committed_file(Path::new(FILE))? else {
        return Ok(current.clone());
    };
    let source = String::from_utf8(source).with_context(|| format!("committed {FILE}"))?;
    let settings: serde_json::Value =
        strict_yaml::decode(&source).with_context(|| format!("committed {FILE}"))?;
    Ok(current.recorded_in(&settings))
}

pub(super) fn inside(root: &Path, value: &str) -> Result<Located> {
    fs::relative(root, value)?;
    located(root, value)
}

pub(super) fn located(root: &Path, value: &str) -> Result<Located> {
    let Trace { links, file } = fs::traced(root, value)?;
    Ok(Located { links, file })
}
