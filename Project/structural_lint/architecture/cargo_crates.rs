use super::{
    cargo_command::{Tested, manifest},
    cargo_layout::{Asked, Code, manifest_layout},
    cargo_manifest::{Manifest, PackageDirectory, package_around},
};
use crate::structural_lint::architecture::rust_semantics::{
    ModulePaths, Noted, Project, TestCode, module_paths,
};
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct CargoModules {
    pub files: BTreeMap<PathBuf, Vec<Vec<String>>>,
    pub packages: BTreeSet<PathBuf>,
    pub gaps: Vec<Unread>,
}

pub struct Unread {
    pub file: PathBuf,
    pub place: String,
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
    let asked = Asked {
        tested: Tested::of(argv)?,
        code: Code::Reached,
    };
    let layout = manifest_layout(root, &manifest.to_string_lossy(), &asked)?;
    let tested = BTreeSet::from_iter(layout.roots.iter().map(PathBuf::from));
    let crates = root_files(layout.crates);
    let roots = BTreeSet::from_iter(tested.iter().chain(crates.values()));
    let roots = roots.into_iter().filter(|root| sources.contains_key(*root));
    let roots = Vec::from_iter(roots.cloned());
    let named = BTreeSet::new();
    let project = Project {
        texts: &sources,
        roots: &roots,
        crates: &crates,
        external: &layout.externals,
        named: &named,
        test_code: &TestCode::new(),
    };
    let ModulePaths { files, gaps } = module_paths(project, &tested)?;
    let gaps = gaps.into_iter().filter(|gap| {
        let is_read = files.contains_key(gap.place.file);
        is_read || is_tested(root, &layout.packages, gap)
    });
    Ok(CargoModules {
        gaps: gaps.map(unread).collect(),
        files: owned(files),
        packages: layout.packages,
    })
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

fn is_tested(root: &Path, packages: &BTreeSet<PathBuf>, gap: &Noted<'_>) -> bool {
    let package = package_around(root, gap.place.file);
    package.is_none_or(|package| packages.contains(package))
}

fn unread(gap: Noted<'_>) -> Unread {
    let Noted { place, text } = gap;
    let (file, line) = (place.file.display(), place.line);
    Unread {
        file: place.file.to_path_buf(),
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
    let built = manifest.package.as_ref();
    let roots = built.map(|built| package.programs(&manifest, built));
    Ok(Programs {
        library: library.is_some_and(|path| Path::new(&path).ends_with("lib.rs")),
        roots: roots
            .transpose()?
            .into_iter()
            .flatten()
            .map(PathBuf::from)
            .collect(),
    })
}
