use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use serde::{Deserialize, de::IgnoredAny};
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Manifest {
    pub package: Option<Package>,
    pub lib: Target,
    pub bin: Vec<Target>,
    pub example: Vec<Target>,
    pub test: Vec<Target>,
    pub bench: Vec<Target>,
    pub workspace: Workspace,
    #[serde(flatten)]
    pub dependencies: Dependencies,
    pub target: BTreeMap<String, Dependencies>,
}

#[derive(Deserialize)]
pub(super) struct Package {
    pub name: String,
    pub build: Option<toml::Value>,
    #[serde(default = "discovered_by_default")]
    pub autobins: bool,
}

fn discovered_by_default() -> bool {
    true
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Dependencies {
    pub dependencies: BTreeMap<String, IgnoredAny>,
    #[serde(rename = "dev-dependencies")]
    pub development: BTreeMap<String, IgnoredAny>,
    #[serde(rename = "build-dependencies")]
    pub build: BTreeMap<String, IgnoredAny>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Target {
    pub name: Option<String>,
    pub path: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Workspace {
    pub members: Vec<String>,
    pub exclude: Vec<String>,
}

impl Manifest {
    pub fn read(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)?;
        toml::from_str(&text).with_context(|| format!("parse {}", path.display()))
    }
}

#[derive(Clone, Copy)]
pub struct PackageDirectory<'a> {
    pub root: &'a Path,
    pub directory: &'a Path,
}

impl PackageDirectory<'_> {
    pub(super) fn library(self, manifest: &Manifest) -> Option<String> {
        self.existing(manifest.lib.path.as_deref().unwrap_or("src/lib.rs"))
    }

    pub(super) fn programs(self, manifest: &Manifest, package: &Package) -> Result<Vec<String>> {
        let declared = manifest.bin.iter();
        let mut found: Vec<String> = declared
            .filter_map(|target| self.declared_program(target, package))
            .collect();
        if package.autobins {
            found.extend(self.discovered_programs()?);
        }
        Ok(found)
    }

    fn declared_program(self, target: &Target, package: &Package) -> Option<String> {
        if let Some(path) = &target.path {
            return self.existing(path);
        }
        let name = target.name.as_deref()?;
        let main = (name == package.name).then(|| "src/main.rs".to_owned());
        [
            format!("src/bin/{name}.rs"),
            format!("src/bin/{name}/main.rs"),
        ]
        .into_iter()
        .chain(main)
        .find_map(|path| self.existing(&path))
    }

    fn discovered_programs(self) -> Result<Vec<String>> {
        let mut found: Vec<String> = self.existing("src/main.rs").into_iter().collect();
        let directory = self.root.join(self.directory).join("src/bin");
        let Some(entries) = fs::present(fs::read_dir(&directory))? else {
            return Ok(found);
        };
        let mut names = Vec::new();
        for entry in entries {
            names.push(entry?.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        found.extend(names.iter().filter_map(|name| {
            let file = name.ends_with(".rs").then(|| format!("src/bin/{name}"));
            self.existing(&file.unwrap_or_else(|| format!("src/bin/{name}/main.rs")))
        }));
        Ok(found)
    }

    pub(super) fn existing(self, path: &str) -> Option<String> {
        let mut relative = PathBuf::new();
        for component in self.directory.join(path).components() {
            match component {
                Component::Normal(part) => relative.push(part),
                Component::CurDir => {}
                Component::ParentDir => {
                    let escaped = !relative.pop();
                    if escaped {
                        return None;
                    }
                }
                Component::Prefix(_) | Component::RootDir => return None,
            }
        }
        let file = self.root.join(&relative).is_file();
        file.then(|| relative.to_string_lossy().into_owned())
    }
}
