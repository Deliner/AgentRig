use super::{
    cargo_layout::manifest_layout,
    cargo_manifest::{Manifest, PackageDirectory},
};
use crate::structural_lint::architecture::rust_semantics::{
    ModulePaths, Noted, Project, module_paths,
};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct CargoModules {
    pub files: BTreeMap<PathBuf, Vec<Vec<String>>>,
    pub packages: BTreeSet<PathBuf>,
    pub gaps: Vec<String>,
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
    let layout = manifest_layout(root, &manifest.to_string_lossy())?;
    let roots = layout.roots.iter().map(PathBuf::from);
    let roots = Vec::from_iter(roots.filter(|root| sources.contains_key(root)));
    let crates = layout.crates.into_iter();
    let crates = crates.map(|(name, root)| (name, PathBuf::from(root)));
    let crates = BTreeMap::from_iter(crates);
    let named = BTreeSet::new();
    let ModulePaths { files, gaps } = module_paths(Project {
        texts: &sources,
        roots: &roots,
        crates: &crates,
        external: &layout.externals,
        named: &named,
    })?;
    let files = files.into_iter();
    Ok(CargoModules {
        files: files
            .map(|(file, paths)| (file.to_path_buf(), Vec::from_iter(paths)))
            .collect(),
        packages: layout.packages,
        gaps: gaps.into_iter().map(located).collect(),
    })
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

fn located(gap: Noted<'_>) -> String {
    let Noted { place, text } = gap;
    let (file, line) = (place.file.display(), place.line);
    format!("{file}:{line}: {text}")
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

fn manifest(root: &Path, argv: &[String], cwd: &str) -> Result<Option<PathBuf>> {
    let flag = argv.iter().position(|arg| arg == "--manifest-path");
    let separate = flag
        .and_then(|index| argv.get(index + 1))
        .map(String::as_str);
    let joined = argv
        .iter()
        .find_map(|arg| arg.strip_prefix("--manifest-path="));
    let named = root
        .join(cwd)
        .join(separate.or(joined).unwrap_or("Cargo.toml"));
    let Some(manifest) = fs::present(fs::canonicalize(&named))? else {
        return Ok(None);
    };
    let inside = manifest.strip_prefix(root).with_context(|| {
        format!(
            "cargo manifest {} lies outside the project",
            named.display()
        )
    })?;
    Ok(Some(inside.to_path_buf()))
}
