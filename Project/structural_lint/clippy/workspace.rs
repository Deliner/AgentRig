use super::invocation::Features;
use anyhow::{Context, Result};
use serde::{Deserialize, de::IgnoredAny};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const LIBRARY_KINDS: [&str; 6] = ["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"];
const DEFAULT_FEATURE: &str = "default";

#[derive(Deserialize)]
struct Metadata {
    workspace_root: PathBuf,
    packages: Vec<Package>,
}
#[derive(Deserialize)]
struct Package {
    manifest_path: PathBuf,
    targets: Vec<Target>,
    features: BTreeMap<String, IgnoredAny>,
}
#[derive(Deserialize)]
struct Target {
    kind: Vec<String>,
}

pub(super) struct Workspace {
    pub root: PathBuf,
    pub packages: Vec<PathBuf>,
    pub library: bool,
    pub features: &'static [Features],
}

pub(super) fn read(metadata: &[u8]) -> Result<Workspace> {
    let metadata: Metadata = serde_json::from_slice(metadata).context("parse cargo metadata")?;
    let packages = &metadata.packages;
    let mut kinds = packages
        .iter()
        .flat_map(|package| &package.targets)
        .flat_map(|target| &target.kind);
    let library = kinds.any(|kind| LIBRARY_KINDS.contains(&kind.as_str()));
    let mut names = packages.iter().flat_map(|package| package.features.keys());
    let optional = names.any(|name| name != DEFAULT_FEATURE);
    let features: &[Features] = if optional {
        &[Features::Default, Features::All]
    } else {
        &[Features::Default]
    };
    let directories = packages
        .iter()
        .filter_map(|package| package.manifest_path.parent());
    Ok(Workspace {
        packages: directories.map(Path::to_path_buf).collect(),
        root: metadata.workspace_root,
        library,
        features,
    })
}
