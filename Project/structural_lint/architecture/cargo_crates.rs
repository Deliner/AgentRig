use super::{
    cargo_command::manifest,
    cargo_layout::{Asked, every_root, tested_code},
    cargo_manifest::{Manifest, PackageDirectory, package_around},
};
use crate::structural_lint::architecture::rust_semantics::{
    ModulePaths, Noted, Project, TestCode, module_paths,
};
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use span::Edition;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct CargoModules {
    pub files: BTreeMap<PathBuf, Vec<Vec<String>>>,
    pub gaps: Vec<Unread>,
    pub elsewhere: Elsewhere,
}

pub struct Unread {
    pub place: String,
}

#[derive(Default)]
pub struct Elsewhere {
    files: BTreeSet<PathBuf>,
    unread: BTreeSet<PathBuf>,
}

impl Elsewhere {
    pub fn explains(&self, file: &Path, package: Option<&Path>) -> bool {
        self.files.contains(file) || package.is_some_and(|package| self.unread.contains(package))
    }
}

// DECISION: D238
// DECISION: D304
pub fn cargo_modules(
    root: &Path,
    files: &[PathBuf],
    argv: &[String],
    cwd: &str,
) -> Result<CargoModules> {
    let Some(manifest) = manifest(root, argv, cwd)? else {
        return Ok(CargoModules::default());
    };
    let sources = rust_texts(root, files)?;
    let code = tested_code(root, &manifest.to_string_lossy(), &Asked::by(argv)?)?;
    let crates = root_files(code.names.crates);
    let roots = BTreeSet::from_iter(code.roots.keys().chain(crates.values()));
    let roots = present(roots, &sources);
    let project = Project {
        texts: &sources,
        roots: &roots,
        crates: &crates,
        external: &code.names.externals,
        named: &BTreeSet::new(),
        test_code: &TestCode::new(),
    };
    let tested = module_paths(project, &code.roots)?;
    let is_whole = tested.gaps.is_empty();
    if is_whole {
        return Ok(CargoModules {
            files: owned(tested.files),
            ..CargoModules::default()
        });
    }
    let every = roots_around(root, &sources)?;
    let roots = present(every.keys().collect(), &sources);
    let project = Project {
        roots: &roots,
        ..project
    };
    let whole = module_paths(project, &every)?;
    Ok(Readings { tested, whole }.compared(root, &code.packages))
}

struct Readings<'a> {
    tested: ModulePaths<'a>,
    whole: ModulePaths<'a>,
}

impl Readings<'_> {
    fn compared(self, root: &Path, packages: &BTreeSet<PathBuf>) -> CargoModules {
        let Self { tested, whole } = self;
        let is_tested = |file: &Path| {
            let package = package_around(root, file);
            package.is_none_or(|package| packages.contains(package))
        };
        let gaps = BTreeSet::from_iter(tested.gaps.into_iter().chain(whole.gaps));
        let (gaps, others): (Vec<_>, Vec<_>) = gaps.into_iter().partition(|gap| {
            let file = gap.place.file;
            let is_left = is_tested(file) && !whole.files.contains_key(file);
            tested.files.contains_key(file) || is_left
        });
        let others = others.iter().map(|gap| gap.place.file);
        let others = others.filter(|file| !is_tested(file));
        let unread = others.filter_map(|file| package_around(root, file));
        CargoModules {
            gaps: gaps.into_iter().map(unread_place).collect(),
            elsewhere: Elsewhere {
                unread: unread.map(Path::to_path_buf).collect(),
                files: whole.files.into_keys().map(Path::to_path_buf).collect(),
            },
            files: owned(tested.files),
        }
    }
}

fn present(roots: BTreeSet<&PathBuf>, sources: &BTreeMap<PathBuf, String>) -> Vec<PathBuf> {
    let roots = roots.into_iter();
    let roots = roots.filter(|root| sources.contains_key(*root));
    roots.cloned().collect()
}

fn roots_around(
    root: &Path,
    sources: &BTreeMap<PathBuf, String>,
) -> Result<BTreeMap<PathBuf, Edition>> {
    let packages = sources.keys().filter_map(|file| package_around(root, file));
    let mut every = BTreeMap::new();
    for directory in BTreeSet::from_iter(packages) {
        let roots = every_root(PackageDirectory { root, directory })?;
        every.extend(roots.into_iter().map(|root| (root, Edition::LATEST)));
    }
    Ok(every)
}

fn owned(files: BTreeMap<&Path, BTreeSet<Vec<String>>>) -> BTreeMap<PathBuf, Vec<Vec<String>>> {
    let files = files.into_iter();
    files
        .map(|(file, paths)| (file.to_path_buf(), Vec::from_iter(paths)))
        .collect()
}

fn root_files(crates: BTreeMap<String, String>) -> BTreeMap<String, PathBuf> {
    let crates = crates.into_iter();
    crates
        .map(|(name, root)| (name, PathBuf::from(root)))
        .collect()
}

fn rust_texts(root: &Path, files: &[PathBuf]) -> Result<BTreeMap<PathBuf, String>> {
    let is_rust = |path: &PathBuf| path.extension().is_some_and(|extension| extension == "rs");
    let files = files.iter().filter(|path| is_rust(path));
    let texts = files.map(|path| {
        let text = fs::read_text(root.join(path))?;
        Ok(text.map(|text| (path.clone(), text)))
    });
    texts.filter_map(Result::transpose).collect()
}

fn unread_place(gap: Noted<'_>) -> Unread {
    let Noted { place, text } = gap;
    let (file, line) = (place.file.display(), place.line);
    Unread {
        place: format!("{file}:{line}: {text}"),
    }
}

pub struct Programs {
    pub library: bool,
    pub roots: BTreeSet<PathBuf>,
}

pub fn programs(package: PackageDirectory<'_>) -> Result<Programs> {
    let directory = package.root.join(package.directory);
    let manifest = Manifest::read(&directory.join("Cargo.toml"))?;
    let library = package.library(&manifest);
    let roots = package.programs(&manifest)?.into_iter();
    Ok(Programs {
        library: library.is_some_and(|path| Path::new(&path).ends_with("lib.rs")),
        roots: roots.map(|built| PathBuf::from(built.file)).collect(),
    })
}
