use super::{
    cargo_command::{Targets, Tested},
    cargo_manifest::{Manifest, PackageDirectory},
    cargo_workspace::{Found, Package, Packages},
};
use anyhow::Result;
use span::Edition;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub struct Layout {
    pub manifest: String,
    pub roots: Vec<String>,
    pub crates: BTreeMap<String, String>,
    pub externals: BTreeSet<String>,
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
    let packages = Packages::around(package_of(root, &manifest))?;
    let found = packages.found()?;
    let code = Vec::from_iter(&found.joined);
    let Names { crates, externals } = Names::of(&code, &libraries(root, &found));
    let mut layout = Layout {
        crates,
        externals,
        ..Layout::of(manifest)
    };
    for package in &found.joined {
        layout.add(place(root, package), &package.manifest)?;
    }
    Ok(layout)
}

pub(super) struct Asked {
    packages: Tested,
    targets: Targets,
}

impl Asked {
    pub fn by(argv: &[String]) -> Result<Self> {
        Ok(Self {
            packages: Tested::of(argv)?,
            targets: Targets::of(argv)?,
        })
    }
}

pub(super) struct TestedCode {
    pub roots: BTreeMap<PathBuf, Edition>,
    pub packages: BTreeSet<PathBuf>,
    pub names: Names,
}

pub(super) fn tested_code(root: &Path, manifest: &str, asked: &Asked) -> Result<TestedCode> {
    let packages = Packages::around(package_of(root, manifest))?;
    let found = packages.found()?;
    let mut roots = BTreeMap::new();
    let mut tested = BTreeSet::new();
    for package in packages.tested(&asked.packages, &found)? {
        tested.insert(package.directory.clone());
        let built = place(root, package).built(&package.manifest)?;
        let run = built.into_iter().filter(|built| asked.targets.run(built));
        roots.extend(run.map(|built| (PathBuf::from(built.file), package.edition)));
    }
    let code = Vec::from_iter(found.joined.iter().chain(&found.beside));
    Ok(TestedCode {
        roots,
        packages: tested,
        names: Names::of(&code, &libraries(root, &found)),
    })
}

pub(super) fn every_root(package: PackageDirectory<'_>) -> Result<Vec<PathBuf>> {
    let written = package.root.join(package.directory).join("Cargo.toml");
    let manifest = Manifest::read(&written)?;
    let built = package.built(&manifest)?;
    let files = built.into_iter().map(|built| built.file);
    let files = files.chain(package.build_script(&manifest));
    Ok(files.map(PathBuf::from).collect())
}

fn package_of<'p>(root: &'p Path, manifest: &'p str) -> PackageDirectory<'p> {
    let directory = Path::new(manifest).parent().unwrap_or(Path::new(""));
    PackageDirectory { root, directory }
}

impl Layout {
    fn add(&mut self, package: PackageDirectory<'_>, manifest: &Manifest) -> Result<()> {
        let only_a_workspace = manifest.package.is_none();
        if only_a_workspace {
            return Ok(());
        }
        let library = package.library(manifest);
        let programs = package.programs(manifest)?;
        let programs = programs.into_iter().map(|built| built.file);
        let others = [&manifest.example, &manifest.test, &manifest.bench]
            .into_iter()
            .flatten()
            .filter_map(|target| package.existing(target.path.as_deref()?))
            .chain(package.build_script(manifest));
        for path in library.into_iter().chain(programs).chain(others) {
            let fresh = !self.roots.contains(&path);
            if fresh {
                self.roots.push(path);
            }
        }
        Ok(())
    }
}

pub(super) struct Names {
    pub crates: BTreeMap<String, String>,
    pub externals: BTreeSet<String>,
}

struct Library {
    name: String,
    file: String,
}

type Libraries<'p> = BTreeMap<&'p Path, Library>;

fn libraries<'p>(root: &Path, found: &'p Found) -> Libraries<'p> {
    let packages = found.joined.iter().chain(&found.beside);
    let built = packages.filter_map(|package| {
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
