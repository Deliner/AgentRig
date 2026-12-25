use crate::settings_model::diagnostics::named_skills::project_skill_files;
use crate::settings_model::project_model::{Config, FILE, Paths, fixed_values, module};
use crate::system_access::fs_with_context as fs;
use anyhow::{Result, ensure};
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

// DECISION: D038
const MODULES: [&str; 7] = [
    "git", "commands", "checks", "hooks", "oracles", "tools", "rust",
];
const DIRECTORY: &str = ".agentrig";

fn yaml<T: DeserializeOwned>(path: &Path) -> Result<T> {
    crate::settings_model::strict_yaml::read(path, |path| {
        crate::system_access::fs_with_context::read_to_string(path)
    })
}
fn refuse_unread(root: &Path, settings: &str) -> Result<()> {
    for entry in fs::read_dir(root.join(DIRECTORY))? {
        let name = entry?.file_name();
        let path = format!("{DIRECTORY}/{name}", name = name.to_string_lossy());
        let yaml = Path::new(&name)
            .extension()
            .is_some_and(|extension| extension == "yaml" || extension == "yml");
        let read = path == FILE || MODULES.iter().any(|section| module(section) == path);
        let named = settings.contains(&path);
        ensure!(
            !yaml || read || named,
            "{path} has no effect: it is no configuration module and no setting names it; give it the name of a module ({modules}) or ask the user to remove it",
            modules = MODULES.join(", ")
        );
    }
    Ok(())
}
pub(super) fn read(root: &Path) -> Result<Config> {
    let mut sections: serde_json::Map<String, serde_json::Value> = yaml(&root.join(FILE))?;
    for section in MODULES {
        let path = module(section);
        ensure!(
            !sections.contains_key(section),
            "{FILE}: move {section} to {path}"
        );
        let file = root.join(&path);
        let present = fs::present(fs::symlink_metadata(&file))?.is_some();
        if present {
            sections.insert(section.into(), yaml(&file)?);
        }
    }
    refuse_unread(root, &serde_json::to_string(&sections)?)?;
    serde_path_to_error::deserialize(serde_json::Value::Object(sections)).map_err(|error| {
        let field = error.path().to_string();
        let section = field.split(['.', '[']).next().unwrap_or_default();
        let owned = MODULES.contains(&section);
        let file = if owned { module(section) } else { FILE.into() };
        anyhow::anyhow!("{file}: {error}")
    })
}
// DECISION: D276
pub(super) fn path_settings(root: &Path) -> Result<Paths> {
    let mut document: serde_json::Value = yaml(&root.join(FILE))?;
    Ok(serde_json::from_value(document["paths"].take())?)
}
// DECISION: D276
// DECISION: D298
pub fn closed_without_paths(root: &Path) -> Vec<PathBuf> {
    let named = path_settings(root).map(|paths| paths.project_skills());
    let closed = fixed_values().into_iter().chain(named);
    closed
        .map(|path| root.join(path).trim_prefix(root).to_path_buf())
        .collect()
}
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
            .and_then(|path| crate::system_access::fs_with_context::relative(root, path).ok())
            .and_then(|path| path.strip_prefix(root).ok().map(Path::to_owned));
        sources.extend(referenced);
    }
    let skills = path_settings(root).and_then(|paths| project_skill_files(root, &paths));
    sources.extend(skills.into_iter().flatten());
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
            source: crate::settings_model::strict_yaml::encode(&value)?,
        });
    }
    files.push(ModuleFile {
        path: FILE.into(),
        source: crate::settings_model::strict_yaml::encode(&sections)?,
    });
    Ok(files)
}
pub(super) fn project_root(path: &Path) -> Result<PathBuf> {
    Ok(crate::system_access::fs_with_context::canonicalize(path)?)
}
