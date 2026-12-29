use super::cargo_manifest::{Manifest, PackageDirectory, Workspace};
use crate::structural_lint::architecture::rust_semantics::{
    ModulePaths, Noted, Project, module_paths,
};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use globset::Glob;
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
            manifest: format!("{source}/Cargo.toml"),
            roots: vec![format!("{source}/src/lib.rs")],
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
    manifest_layout(root, &manifest)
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
    let texts = files.map(|path| Ok((path.clone(), fs::read_to_string(root.join(path))?)));
    texts.collect()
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

fn manifest_layout(root: &Path, manifest: &str) -> Result<Layout> {
    let directory = Path::new(manifest).parent().unwrap_or(Path::new(""));
    let parsed = Manifest::read(&root.join(manifest))?;
    let mut layout = Layout {
        manifest: manifest.to_owned(),
        roots: Vec::new(),
        crates: BTreeMap::new(),
        externals: BTreeSet::new(),
        packages: BTreeSet::new(),
    };
    let workspace = PackageDirectory { root, directory };
    workspace.add(&parsed, &mut layout)?;
    for member in workspace.members(&parsed.workspace)? {
        let path = root.join(&member).join("Cargo.toml");
        let package = path.is_file();
        if package {
            let directory = &member;
            PackageDirectory { root, directory }.add(&Manifest::read(&path)?, &mut layout)?;
        }
    }
    Ok(layout)
}

impl PackageDirectory<'_> {
    fn add(self, manifest: &Manifest, layout: &mut Layout) -> Result<()> {
        let Some(package) = &manifest.package else {
            return Ok(());
        };
        layout.packages.insert(self.directory.to_path_buf());
        let library = self.library(manifest);
        if let Some(path) = &library {
            layout
                .crates
                .insert(package.name.replace('-', "_"), path.clone());
        }
        let build = match &package.build {
            None | Some(toml::Value::Boolean(true)) => Some("build.rs"),
            Some(toml::Value::String(path)) => Some(path.as_str()),
            Some(_) => None,
        };
        let programs = self.programs(manifest, package)?;
        let others = [&manifest.example, &manifest.test, &manifest.bench]
            .into_iter()
            .flatten()
            .filter_map(|target| target.path.as_deref())
            .chain(build)
            .filter_map(|path| self.existing(path));
        for path in library.into_iter().chain(programs).chain(others) {
            let fresh = !layout.roots.contains(&path);
            if fresh {
                layout.roots.push(path);
            }
        }
        layout.externals.extend(dependency_names(manifest));
        Ok(())
    }

    fn members(self, workspace: &Workspace) -> Result<Vec<PathBuf>> {
        let mut found = Vec::new();
        for pattern in &workspace.members {
            let mut paths = vec![self.directory.to_path_buf()];
            for segment in pattern.split('/') {
                paths = expand(self.root, &paths, segment)?;
            }
            found.extend(paths);
        }
        let base = self.root.join(self.directory);
        found.retain(|member| {
            let path = self.root.join(member);
            let excluded = workspace
                .exclude
                .iter()
                .any(|skip| path.starts_with(base.join(skip)));
            !excluded
        });
        Ok(found)
    }
}

fn dependency_names(manifest: &Manifest) -> impl Iterator<Item = String> + '_ {
    std::iter::once(&manifest.dependencies)
        .chain(manifest.target.values())
        .flat_map(|table| {
            let development = table.development.keys();
            table
                .dependencies
                .keys()
                .chain(development)
                .chain(table.build.keys())
        })
        .map(|name| name.replace('-', "_"))
}

fn expand(root: &Path, paths: &[PathBuf], segment: &str) -> Result<Vec<PathBuf>> {
    let recursive = segment == "**";
    if recursive {
        return descendants(root, paths);
    }
    let literal = !segment.contains(['*', '?', '[']);
    if literal {
        return Ok(paths.iter().map(|path| path.join(segment)).collect());
    }
    let matcher = Glob::new(segment)?.compile_matcher();
    let mut expanded = Vec::new();
    for path in paths {
        let directory = root.join(path);
        let Some(entries) = fs::present(fs::read_dir(&directory))? else {
            continue;
        };
        for entry in entries {
            let name = entry?.file_name();
            let selected = matcher.is_match(&name) && directory.join(&name).is_dir();
            if selected {
                expanded.push(path.join(name));
            }
        }
    }
    expanded.sort();
    Ok(expanded)
}

fn descendants(root: &Path, paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut level = paths.to_vec();
    while !level.is_empty() {
        let children = expand(root, &level, "*")?;
        found.append(&mut level);
        level = children;
    }
    found.sort();
    Ok(found)
}
