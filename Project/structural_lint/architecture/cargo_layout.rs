use super::{
    cargo_command::Tested,
    cargo_manifest::PackageDirectory,
    cargo_workspace::{Found, Package, Packages},
};
use anyhow::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub struct Layout {
    pub manifest: String,
    pub roots: Vec<String>,
    pub crates: BTreeMap<String, String>,
    pub externals: BTreeSet<String>,
    pub packages: BTreeSet<PathBuf>,
}

impl Layout {
    pub fn fallback(source: &str) -> Self {
        Self {
            roots: vec![format!("{source}/src/lib.rs")],
            ..Self::of(format!("{source}/Cargo.toml"))
        }
    }

    fn of(manifest: String) -> Self {
        Self {
            manifest,
            roots: Vec::new(),
            crates: BTreeMap::new(),
            externals: BTreeSet::new(),
            packages: BTreeSet::new(),
        }
    }
}

pub fn layout(root: &Path, source: &str) -> Result<Layout> {
    let found = [format!("{source}/Cargo.toml"), "Cargo.toml".to_owned()]
        .into_iter()
        .find(|candidate| root.join(candidate).is_file());
    let Some(manifest) = found else {
        return Ok(Layout::fallback(source));
    };
    let asked = Asked {
        tested: Tested::AllBut(Vec::new()),
        code: Code::Joined,
    };
    manifest_layout(root, &manifest, &asked)
}

pub(super) enum Code {
    Joined,
    Reached,
}

pub(super) struct Asked {
    pub tested: Tested,
    pub code: Code,
}

pub(super) fn manifest_layout(root: &Path, manifest: &str, asked: &Asked) -> Result<Layout> {
    let directory = Path::new(manifest).parent().unwrap_or(Path::new(""));
    let packages = Packages::around(PackageDirectory { root, directory })?;
    let found = packages.found()?;
    let mut layout = Layout::of(manifest.to_owned());
    for package in packages.tested(&asked.tested, &found)? {
        layout.add(root, package)?;
    }
    let Found { joined, beside } = found;
    let code = match asked.code {
        Code::Joined => Vec::from_iter(&joined),
        Code::Reached => Vec::from_iter(joined.iter().chain(&beside)),
    };
    let all = Vec::from_iter(joined.iter().chain(&beside));
    let Names { crates, externals } = Names::of(&code, &libraries(root, &all));
    layout.crates = crates;
    layout.externals = externals;
    Ok(layout)
}

impl Layout {
    fn add(&mut self, root: &Path, package: &Package) -> Result<()> {
        let manifest = &package.manifest;
        let Some(built) = &manifest.package else {
            return Ok(());
        };
        let directory = place(root, package);
        self.packages.insert(package.directory.clone());
        let build = match &built.build {
            None | Some(toml::Value::Boolean(true)) => Some("build.rs"),
            Some(toml::Value::String(path)) => Some(path.as_str()),
            Some(_) => None,
        };
        let library = directory.library(manifest);
        let programs = directory.programs(manifest, built)?;
        let others = [&manifest.example, &manifest.test, &manifest.bench]
            .into_iter()
            .flatten()
            .filter_map(|target| target.path.as_deref())
            .chain(build)
            .filter_map(|path| directory.existing(path));
        for path in library.into_iter().chain(programs).chain(others) {
            let fresh = !self.roots.contains(&path);
            if fresh {
                self.roots.push(path);
            }
        }
        Ok(())
    }
}

struct Names {
    crates: BTreeMap<String, String>,
    externals: BTreeSet<String>,
}

struct Library {
    name: String,
    file: String,
}

type Libraries<'p> = BTreeMap<&'p Path, Library>;

fn libraries<'p>(root: &Path, packages: &[&'p Package]) -> Libraries<'p> {
    let built = packages.iter().filter_map(|package| {
        let manifest = &package.manifest;
        let lib = manifest.lib.as_ref();
        let named = lib.and_then(|lib| lib.name.as_ref());
        let name = named.or(manifest.package.as_ref().map(|built| &built.name))?;
        let library = Library {
            name: crate_name(name),
            file: place(root, package).library(manifest)?,
        };
        Some((package.directory.as_path(), library))
    });
    built.collect()
}

#[derive(Default)]
struct Meanings {
    files: BTreeMap<String, BTreeSet<String>>,
    own: BTreeSet<String>,
    outside: BTreeSet<String>,
}

impl Names {
    fn of(code: &[&Package], libraries: &Libraries<'_>) -> Self {
        let places = code.iter().map(|package| package.directory.as_path());
        let places = BTreeSet::from_iter(places);
        let mut meanings = Meanings::default();
        for package in code {
            if let Some(library) = libraries.get(package.directory.as_path()) {
                meanings.own.insert(library.name.clone());
                meanings.give(library.name.clone(), library);
            }
            for neighbour in &package.neighbours {
                let directory = neighbour.directory.as_path();
                let library = libraries.get(directory);
                let named = library.map(|library| &library.name);
                let name = neighbour.alias.as_ref().or(named);
                let name = crate_name(name.unwrap_or(&neighbour.name));
                match library.filter(|_| places.contains(directory)) {
                    Some(library) => meanings.give(name, library),
                    None => {
                        meanings.outside.insert(name);
                    }
                }
            }
            meanings.outside.extend(package.outside());
        }
        meanings.settled()
    }
}

impl Meanings {
    fn give(&mut self, name: String, library: &Library) {
        let files = self.files.entry(name).or_default();
        files.insert(library.file.clone());
    }

    fn settled(self) -> Names {
        let Self {
            files,
            own,
            mut outside,
        } = self;
        let mut crates = BTreeMap::new();
        for (name, files) in files {
            let is_own = own.contains(&name) || !outside.contains(&name);
            let mut files = files.into_iter();
            match (files.next(), files.next()) {
                (Some(only), None) if is_own => {
                    outside.remove(&name);
                    crates.insert(name, only);
                }
                _ => {
                    outside.insert(name);
                }
            }
        }
        Names {
            crates,
            externals: outside,
        }
    }
}

impl Package {
    fn outside(&self) -> impl Iterator<Item = String> {
        let needed = self.manifest.needed().map(|(name, _)| name);
        let outside = needed.filter(|name| {
            let mut neighbours = self.neighbours.iter();
            !neighbours.any(|neighbour| neighbour.name == **name)
        });
        outside.map(|name| crate_name(name))
    }
}

fn place<'p>(root: &'p Path, package: &'p Package) -> PackageDirectory<'p> {
    PackageDirectory {
        root,
        directory: &package.directory,
    }
}

fn crate_name(written: &str) -> String {
    written.replace('-', "_")
}
