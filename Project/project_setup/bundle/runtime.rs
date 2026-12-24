use super::contents::Files;
use crate::settings_model::project_model::Config;
use crate::settings_model::project_model::Context;
use crate::system_access::console;
use crate::system_access::fs_with_context::{self as fs, Permissions, PermissionsExt};
use crate::system_access::vcs::ensure_storable;
use anyhow::Result;
use std::{io::Write, path::Path};

const LAUNCHER: &str = r#"#!/bin/sh
set -eu
system=$(uname -sm)
case $system in
Darwin\ *) os=macos ;;
Linux\ *) os=linux ;;
*) os=${system%% *} ;;
esac
platform=$os-${system#* }
runtime=${0%/*}/$platform/agentrig
if [ -x "$runtime" ]; then exec "$runtime" "$@"; fi
echo "agentrig: no runtime for $platform in ${0%/*}" >&2
echo "add it from the project root with an AgentRig built for $platform: agentrig runtime-add" >&2
exit 2
"#;

// DECISION: D150
pub(super) fn files(config: &Config) -> Result<Files> {
    let [launcher, runtime] = paths(config);
    Ok(Files::from([
        (launcher, LAUNCHER.as_bytes().to_vec()),
        (runtime, fs::read(std::env::current_exe()?)?),
    ]))
}

fn paths(config: &Config) -> [String; 2] {
    let arch = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "arm64",
        (_, arch) => arch,
    };
    let platform = format!("{}-{arch}", std::env::consts::OS);
    let runtime = format!("bin/{platform}/agentrig");
    ["bin/agentrig", runtime.as_str()].map(|path| config.paths.service_path(path))
}

// DECISION: D150
pub fn storable(context: &Context) -> Result<()> {
    ensure_storable(Some(&context.root), &paths(&context.config))
}

// DECISION: D150
pub fn add(context: &Context) -> Result<i32> {
    storable(context)?;
    for (path, contents) in files(&context.config)? {
        replace(&context.root.join(&path), &contents)?;
        console::stdout(format!("installed {path}"));
    }
    Ok(0)
}

fn replace(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("runtime path needs a parent"))?;
    fs::create_dir_all(parent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(contents)?;
    temporary
        .as_file()
        .set_permissions(Permissions::from_mode(0o755))?;
    temporary.persist(path)?;
    Ok(())
}
