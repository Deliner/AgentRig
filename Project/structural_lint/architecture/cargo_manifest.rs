use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use serde::{Deserialize, Deserializer};
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Manifest {
    #[serde(alias = "project")]
    pub package: Option<Package>,
    pub lib: Option<Target>,
    pub bin: Vec<Target>,
    pub example: Vec<Target>,
    pub test: Vec<Target>,
    pub bench: Vec<Target>,
    pub workspace: Option<Workspace>,
    #[serde(flatten)]
    pub dependencies: Dependencies,
    pub target: BTreeMap<String, Dependencies>,
}

#[derive(Deserialize)]
pub(super) struct Package {
    pub name: String,
    pub build: Option<toml::Value>,
    pub edition: Option<toml::Value>,
    #[serde(default)]
    pub autolib: Switch,
    pub autobins: Option<Switch>,
    pub autoexamples: Option<Switch>,
    pub autotests: Option<Switch>,
    pub autobenches: Option<Switch>,
    pub workspace: Option<String>,
}

impl Package {
    pub fn is_of_the_first_edition(&self) -> bool {
        match &self.edition {
            None => true,
            Some(edition) => edition.as_str() == Some("2015"),
        }
    }

    pub fn finds_files(&self, asked: Option<Switch>, written: &[Target]) -> Switch {
        let leaves_files = self.is_of_the_first_edition() && !written.is_empty();
        asked.unwrap_or(match leaves_files {
            true => Switch::Off,
            false => Switch::On,
        })
    }
}

#[derive(Clone, Copy, Default)]
pub(super) enum Switch {
    #[default]
    On,
    Off,
}

impl<'de> Deserialize<'de> for Switch {
    fn deserialize<D: Deserializer<'de>>(written: D) -> Result<Self, D::Error> {
        let is_on = bool::deserialize(written)?;
        Ok(match is_on {
            true => Self::On,
            false => Self::Off,
        })
    }
}

impl Switch {
    pub fn is_on(self) -> bool {
        match self {
            Self::On => true,
            Self::Off => false,
        }
    }
}

type Needed = BTreeMap<String, toml::Value>;

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Dependencies {
    pub dependencies: Needed,
    #[serde(rename = "dev-dependencies")]
    pub development: Option<Needed>,
    #[serde(rename = "dev_dependencies")]
    pub old_development: Option<Needed>,
    #[serde(rename = "build-dependencies")]
    pub build: Option<Needed>,
    #[serde(rename = "build_dependencies")]
    pub old_build: Option<Needed>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub(super) struct Target {
    pub name: Option<String>,
    pub path: Option<String>,
    pub test: Option<Switch>,
    pub bench: Option<Switch>,
    pub harness: Option<Switch>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Workspace {
    pub members: Vec<String>,
    pub exclude: Vec<String>,
    #[serde(rename = "default-members")]
    pub default_members: Option<Vec<String>>,
    pub dependencies: Needed,
    pub package: Shared,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Shared {
    pub edition: Option<String>,
}

impl Manifest {
    pub fn read(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)?;
        toml::from_str(&text).with_context(|| format!("parse {}", path.display()))
    }

    pub fn named_workspace(&self, directory: &Path) -> Option<PathBuf> {
        let named = self.package.as_ref()?.workspace.as_ref()?;
        within(&directory.join(named))
    }

    pub fn inherits(&self) -> bool {
        let package = self.package.as_ref();
        let edition = package.and_then(|package| package.edition.as_ref());
        let needed = self.needed().map(|(_, needed)| needed);
        edition.into_iter().chain(needed).any(is_inherited)
    }

    pub fn needed(&self) -> impl Iterator<Item = (&String, &toml::Value)> {
        let tables = [&self.dependencies].into_iter().chain(self.target.values());
        tables.flat_map(|table| {
            let development = table.development.as_ref();
            let development = development.or(table.old_development.as_ref());
            let build = table.build.as_ref().or(table.old_build.as_ref());
            let others = development.into_iter().chain(build).flatten();
            table.dependencies.iter().chain(others)
        })
    }
}

pub(super) fn is_inherited(written: &toml::Value) -> bool {
    written.get("workspace").is_some()
}

#[derive(Clone, Copy)]
pub struct PackageDirectory<'a> {
    pub root: &'a Path,
    pub directory: &'a Path,
}

impl PackageDirectory<'_> {
    pub(super) fn library(self, manifest: &Manifest) -> Option<String> {
        let written = manifest.lib.as_ref();
        let package = manifest.package.as_ref();
        let is_built = written.is_some() || package.is_none_or(|package| package.autolib.is_on());
        let path = written.and_then(|written| written.path.as_deref());
        let path = is_built.then_some(path.unwrap_or("src/lib.rs"));
        let found = path.and_then(|path| self.existing(path));
        found.or_else(|| self.old_library(written?, package?))
    }

    fn old_library(self, written: &Target, package: &Package) -> Option<String> {
        let is_sought = written.path.is_none() && package.is_of_the_first_edition();
        let name = written.name.as_ref().unwrap_or(&package.name);
        let path = is_sought.then(|| format!("src/{}.rs", name.replace('-', "_")));
        path.and_then(|path| self.existing(&path))
    }

    pub(super) fn build_script(self, manifest: &Manifest) -> Option<String> {
        let path = match &manifest.package.as_ref()?.build {
            None | Some(toml::Value::Boolean(true)) => "build.rs",
            Some(toml::Value::String(path)) => path,
            Some(_) => return None,
        };
        self.existing(path)
    }

    pub(super) fn existing(self, path: &str) -> Option<String> {
        let relative = within(&self.directory.join(path))?;
        let file = self.root.join(&relative).is_file();
        file.then(|| relative.to_string_lossy().into_owned())
    }
}

pub(super) fn within(path: &Path) -> Option<PathBuf> {
    let mut relative = PathBuf::new();
    for component in path.components() {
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
    Some(relative)
}

pub fn package_around<'f>(root: &Path, file: &'f Path) -> Option<&'f Path> {
    let mut around = file.ancestors().skip(1);
    around.find(|folder| {
        let manifest = root.join(folder).join("Cargo.toml");
        let only_a_workspace =
            || Manifest::read(&manifest).is_ok_and(|manifest| manifest.package.is_none());
        manifest.is_file() && !only_a_workspace()
    })
}
