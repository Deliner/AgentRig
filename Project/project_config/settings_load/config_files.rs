use crate::shared::project_model::{Config, FILE, Paths, module};
use anyhow::{Result, ensure};
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

// DECISION: D038
const MODULES: [&str; 7] = [
    "git", "commands", "checks", "hooks", "oracles", "tools", "rust",
];

fn yaml<T: DeserializeOwned>(path: &Path) -> Result<T> {
    crate::shared::strict_yaml::read(path, |path| {
        crate::shared::fs_with_context::read_to_string(path)
    })
}
pub fn read(root: &Path) -> Result<Config> {
    let mut sections: serde_json::Map<String, serde_json::Value> = yaml(&root.join(FILE))?;
    for section in MODULES {
        let path = module(section);
        ensure!(
            !sections.contains_key(section),
            "{FILE}: move {section} to {path}"
        );
        let present = root.join(&path).is_file();
        if present {
            sections.insert(section.into(), yaml(&root.join(&path))?);
        }
    }
    serde_path_to_error::deserialize(serde_json::Value::Object(sections)).map_err(|error| {
        let field = error.path().to_string();
        let section = field.split(['.', '[']).next().unwrap_or_default();
        let owned = MODULES.contains(&section);
        let file = if owned { module(section) } else { FILE.into() };
        anyhow::anyhow!("{file}: {error}")
    })
}
// DECISION: D276
pub fn path_settings(root: &Path) -> Result<Paths> {
    let mut document: serde_json::Value = yaml(&root.join(FILE))?;
    Ok(serde_json::from_value(document["paths"].take())?)
}
// DECISION: D045
pub fn sources(root: &Path) -> Vec<PathBuf> {
    let mut sources: Vec<PathBuf> = std::iter::once(FILE.to_owned())
        .chain(MODULES.map(module))
        .map(PathBuf::from)
        .collect();
    for (file, pointer) in [
        (FILE.to_owned(), "/paths/lint"),
        (module("hooks"), "/reminder"),
    ] {
        let document = yaml::<serde_json::Value>(&root.join(file)).ok();
        let referenced = document
            .as_ref()
            .and_then(|document| document.pointer(pointer))
            .and_then(serde_json::Value::as_str)
            .and_then(|path| crate::shared::fs_with_context::relative(root, path).ok())
            .and_then(|path| path.strip_prefix(root).ok().map(Path::to_owned));
        sources.extend(referenced);
    }
    sources
}
pub struct ModuleFile {
    pub path: String,
    pub source: String,
}
pub fn files(config: &Config) -> Result<Vec<ModuleFile>> {
    let serde_json::Value::Object(mut sections) = serde_json::to_value(config)? else {
        anyhow::bail!("configuration must serialize to a mapping")
    };
    let mut files = Vec::new();
    for section in MODULES {
        let value = sections
            .remove(section)
            .ok_or_else(|| anyhow::anyhow!("missing configuration section {section}"))?;
        files.push(ModuleFile {
            path: module(section),
            source: crate::shared::strict_yaml::encode(&value)?,
        });
    }
    files.push(ModuleFile {
        path: FILE.into(),
        source: crate::shared::strict_yaml::encode(&sections)?,
    });
    Ok(files)
}
pub fn project_root(path: &Path) -> Result<PathBuf> {
    Ok(crate::shared::fs_with_context::canonicalize(path)?)
}
