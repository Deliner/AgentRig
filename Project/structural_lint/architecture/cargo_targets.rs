use super::cargo_manifest::{Manifest, Package, PackageDirectory, Switch, Target};
use crate::system_access::fs_with_context as fs;
use anyhow::Result;

const MAIN: &str = "src/main.rs";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Library,
    Program,
    Example,
    Test,
    Bench,
}

pub(super) struct Built {
    pub kind: Kind,
    pub name: String,
    pub file: String,
    pub settings: Target,
}

impl Built {
    pub fn is_tested(&self) -> bool {
        let by_default = match self.kind {
            Kind::Library | Kind::Program | Kind::Test => Switch::On,
            Kind::Example | Kind::Bench => Switch::Off,
        };
        self.settings.test.unwrap_or(by_default).is_on()
    }

    pub fn is_benched(&self) -> bool {
        let by_default = match self.kind {
            Kind::Library | Kind::Program | Kind::Bench => Switch::On,
            Kind::Example | Kind::Test => Switch::Off,
        };
        self.settings.bench.unwrap_or(by_default).is_on()
    }

    pub fn lists_its_tests(&self) -> bool {
        self.settings.harness.unwrap_or(Switch::On).is_on()
    }
}

struct Place<'m> {
    manifest: &'m Manifest,
    package: &'m Package,
    kind: Kind,
    folder: &'static str,
    main: Option<&'m str>,
    written: &'m [Target],
    finds_files: Switch,
}

impl<'m> Place<'m> {
    fn programs(manifest: &'m Manifest, package: &'m Package) -> Self {
        Self {
            manifest,
            package,
            kind: Kind::Program,
            folder: "src/bin",
            main: Some(&package.name),
            written: &manifest.bin,
            finds_files: package.finds_files(package.autobins, &manifest.bin),
        }
    }

    fn others(manifest: &'m Manifest, package: &'m Package) -> [Self; 3] {
        let place = |kind, folder, written: &'m [Target], asked| Self {
            manifest,
            package,
            kind,
            folder,
            main: None,
            written,
            finds_files: package.finds_files(asked, written),
        };
        let (examples, tests) = (&manifest.example, &manifest.test);
        [
            place(Kind::Example, "examples", examples, package.autoexamples),
            place(Kind::Test, "tests", tests, package.autotests),
            place(Kind::Bench, "benches", &manifest.bench, package.autobenches),
        ]
    }

    fn file_of(&self, directory: PackageDirectory<'_>, name: &str) -> Option<String> {
        let folder = self.folder;
        let main = self.main.filter(|main| *main == name);
        let files = [
            format!("{folder}/{name}.rs"),
            format!("{folder}/{name}/main.rs"),
        ];
        let files = files.into_iter().chain(main.map(|_| MAIN.to_owned()));
        let mut files = files.filter_map(|path| directory.existing(&path));
        let (first, second) = (files.next(), files.next());
        let is_settled = first.is_some() && second.is_none();
        if is_settled {
            return first;
        }
        let old = self.old_places(directory, name).into_iter();
        let mut old = old.filter_map(|path| directory.existing(&path));
        old.next().or(first)
    }

    fn old_places(&self, directory: PackageDirectory<'_>, name: &str) -> Vec<String> {
        let is_of_a_later_edition = !self.package.is_of_the_first_edition();
        if is_of_a_later_edition {
            return Vec::new();
        }
        match self.kind {
            Kind::Program => {
                let library = directory.library(self.manifest);
                let by_name = library.is_none().then(|| format!("src/{name}.rs"));
                let others = [MAIN, "src/bin/main.rs"].map(str::to_owned);
                by_name.into_iter().chain(others).collect()
            }
            Kind::Bench => {
                let is_old = name == "bench";
                Vec::from_iter(is_old.then(|| "src/bench.rs".to_owned()))
            }
            Kind::Library | Kind::Example | Kind::Test => Vec::new(),
        }
    }
}

impl PackageDirectory<'_> {
    pub(super) fn built(self, manifest: &Manifest) -> Result<Vec<Built>> {
        let Some(package) = &manifest.package else {
            return Ok(Vec::new());
        };
        let library = self.library(manifest).map(|file| Built {
            kind: Kind::Library,
            name: package.name.clone(),
            file,
            settings: manifest.lib.clone().unwrap_or_default(),
        });
        let mut built = Vec::from_iter(library);
        built.extend(self.programs(manifest)?);
        for place in Place::others(manifest, package) {
            built.extend(self.built_in(&place)?);
        }
        Ok(built)
    }

    pub(super) fn programs(self, manifest: &Manifest) -> Result<Vec<Built>> {
        let package = manifest.package.as_ref();
        let programs = package.map(|package| self.built_in(&Place::programs(manifest, package)));
        Ok(programs.transpose()?.unwrap_or_default())
    }

    fn built_in(self, place: &Place<'_>) -> Result<Vec<Built>> {
        let declared = place.written.iter().filter_map(|target| {
            let name = target.name.clone().unwrap_or_default();
            let file = match &target.path {
                Some(path) => self.existing(path),
                None => place.file_of(self, &name),
            };
            Some(Built {
                kind: place.kind,
                name,
                file: file?,
                settings: target.clone(),
            })
        });
        let mut built = Vec::from_iter(declared);
        let finds_files = place.finds_files.is_on();
        if finds_files {
            let found = self.discovered(place)?.into_iter();
            let fresh = found.filter(|found| {
                let mut declared = built.iter();
                !declared.any(|known| known.name == found.name || known.file == found.file)
            });
            built.extend(Vec::from_iter(fresh));
        }
        Ok(built)
    }

    fn discovered(self, place: &Place<'_>) -> Result<Vec<Built>> {
        let folder = place.folder;
        let built = |name: &str, path: &str| {
            Some(Built {
                kind: place.kind,
                name: name.to_owned(),
                file: self.existing(path)?,
                settings: Target::default(),
            })
        };
        let main = place.main.and_then(|name| built(name, MAIN));
        let mut found = Vec::from_iter(main);
        let directory = self.root.join(self.directory).join(folder);
        let Some(entries) = fs::present(fs::read_dir(&directory))? else {
            return Ok(found);
        };
        let mut names = Vec::new();
        for entry in entries {
            names.push(entry?.file_name().to_string_lossy().into_owned());
        }
        names.retain(|name: &String| !name.starts_with('.'));
        names.sort();
        found.extend(
            names
                .iter()
                .filter_map(|entry| match entry.strip_suffix(".rs") {
                    Some(name) => built(name, &format!("{folder}/{entry}")),
                    None => built(entry, &format!("{folder}/{entry}/main.rs")),
                }),
        );
        Ok(found)
    }
}
