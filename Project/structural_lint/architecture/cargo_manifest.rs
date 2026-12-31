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
    #[serde(default)]
    pub autobins: Discovery,
    #[serde(default)]
    pub autolib: Discovery,
    pub workspace: Option<String>,
}

#[derive(Clone, Copy, Default)]
pub(super) enum Discovery {
    #[default]
    OfFiles,
    OnlyDeclared,
}

impl<'de> Deserialize<'de> for Discovery {
    fn deserialize<D: Deserializer<'de>>(written: D) -> Result<Self, D::Error> {
        let finds_files = bool::deserialize(written)?;
        Ok(match finds_files {
            true => Self::OfFiles,
            false => Self::OnlyDeclared,
        })
    }
}

impl Discovery {
    fn finds_files(self) -> bool {
        match self {
            Self::OfFiles => true,
            Self::OnlyDeclared => false,
        }
    }
}

type Needed = BTreeMap<String, toml::Value>;

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Dependencies {
    pub dependencies: Needed,
    #[serde(rename = "dev-dependencies", alias = "dev_dependencies")]
    pub development: Needed,
    #[serde(rename = "build-dependencies", alias = "build_dependencies")]
    pub build: Needed,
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
    #[serde(rename = "default-members")]
    pub default_members: Option<Vec<String>>,
    pub dependencies: Needed,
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

    pub fn needed(&self) -> impl Iterator<Item = (&String, &toml::Value)> {
        let tables = [&self.dependencies].into_iter().chain(self.target.values());
        tables.flat_map(|table| {
            let development = table.development.iter();
            let others = development.chain(&table.build);
            table.dependencies.iter().chain(others)
        })
    }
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
        let is_built =
            written.is_some() || package.is_none_or(|package| package.autolib.finds_files());
        let path = written.and_then(|written| written.path.as_deref());
        let path = is_built.then_some(path.unwrap_or("src/lib.rs"));
        path.and_then(|path| self.existing(path))
    }

    pub(super) fn programs(self, manifest: &Manifest, package: &Package) -> Result<Vec<String>> {
        let declared = manifest.bin.iter();
        let mut found: Vec<String> = declared
            .filter_map(|target| self.declared_program(target, package))
            .collect();
        let finds_files = package.autobins.finds_files();
        if finds_files {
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
