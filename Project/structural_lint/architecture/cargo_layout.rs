use super::cargo_manifest::{Manifest, PackageDirectory, Workspace, within};
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use globset::Glob;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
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
    manifest_layout(root, &manifest)
}

pub(super) fn manifest_layout(root: &Path, manifest: &str) -> Result<Layout> {
    let base = Path::new(manifest).parent().unwrap_or(Path::new(""));
    let workspace = Manifest::read(&root.join(manifest))?.workspace;
    let mut waiting = VecDeque::from([base.to_path_buf()]);
    if let Some(workspace) = &workspace {
        let directory = base;
        waiting.extend(PackageDirectory { root, directory }.members(workspace)?);
    }
    let mut reading = Reading {
        base: PackageDirectory {
            root,
            directory: base,
        },
        workspace,
        layout: Layout::of(manifest.to_owned()),
        libraries: BTreeMap::new(),
        aliases: Vec::new(),
    };
    let mut seen = BTreeSet::new();
    while let Some(directory) = waiting.pop_front() {
        let fresh = seen.insert(directory.clone());
        let package = root.join(&directory).join("Cargo.toml");
        let unread = fresh && package.is_file();
        if unread {
            waiting.extend(reading.package(&directory, &Manifest::read(&package)?)?);
        }
    }
    Ok(reading.finished())
}

struct Neighbour {
    directory: PathBuf,
    alias: Option<String>,
}

struct Reading<'r> {
    base: PackageDirectory<'r>,
    workspace: Option<Workspace>,
    layout: Layout,
    libraries: BTreeMap<PathBuf, String>,
    aliases: Vec<Neighbour>,
}

impl Reading<'_> {
    fn package(&mut self, directory: &Path, manifest: &Manifest) -> Result<Vec<PathBuf>> {
        let root = self.base.root;
        let own = PackageDirectory { root, directory };
        if let Some(library) = own.add(manifest, &mut self.layout)? {
            self.libraries.insert(directory.to_path_buf(), library);
        }
        let needed = manifest.needed();
        let beside = needed.filter_map(|(name, needed)| self.beside(directory, name, needed));
        let beside = Vec::from_iter(beside);
        let members = beside.iter().map(|neighbour| neighbour.directory.clone());
        let members = Vec::from_iter(members.filter(|member| self.is_a_member(member)));
        self.aliases.extend(beside);
        Ok(members)
    }

    fn beside(&self, directory: &Path, name: &str, needed: &toml::Value) -> Option<Neighbour> {
        let inherited = needed.get("workspace").is_some();
        let (needed, directory) = match inherited {
            true => (
                self.workspace.as_ref()?.dependencies.get(name)?,
                self.base.directory,
            ),
            false => (needed, directory),
        };
        let path = needed.get("path")?.as_str()?;
        let renamed = needed.get("package").is_some();
        Some(Neighbour {
            directory: within(&directory.join(path))?,
            alias: renamed.then(|| crate_name(name)),
        })
    }

    fn is_a_member(&self, member: &Path) -> bool {
        let inside = member.starts_with(self.base.directory);
        let workspace = self.workspace.as_ref();
        inside && workspace.is_some_and(|workspace| !self.base.excludes(workspace, member))
    }

    fn finished(mut self) -> Layout {
        for Neighbour { directory, alias } in self.aliases {
            let library = self.libraries.get(&directory);
            if let (Some(alias), Some(library)) = (alias, library) {
                let crates = self.layout.crates.entry(alias);
                crates.or_insert_with(|| library.clone());
            }
        }
        self.layout
    }
}

impl PackageDirectory<'_> {
    fn add(self, manifest: &Manifest, layout: &mut Layout) -> Result<Option<String>> {
        let Some(package) = &manifest.package else {
            return Ok(None);
        };
        layout.packages.insert(self.directory.to_path_buf());
        let library = self.library(manifest);
        if let Some(path) = &library {
            let name = manifest.lib.name.as_ref().unwrap_or(&package.name);
            layout.crates.insert(crate_name(name), path.clone());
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
        for path in library.iter().cloned().chain(programs).chain(others) {
            let fresh = !layout.roots.contains(&path);
            if fresh {
                layout.roots.push(path);
            }
        }
        let externals = manifest.needed().map(|(name, _)| crate_name(name));
        layout.externals.extend(externals);
        Ok(library)
    }

    fn members(self, workspace: &Workspace) -> Result<Vec<PathBuf>> {
        let mut found = Vec::new();
        for pattern in &workspace.members {
            let mut paths = vec![self.directory.to_path_buf()];
            for segment in pattern.split('/') {
                paths = expand(self.root, &paths, segment)?;
            }
            found.extend(paths.iter().filter_map(|path| within(path)));
        }
        found.retain(|member| !self.excludes(workspace, member));
        Ok(found)
    }

    fn excludes(self, workspace: &Workspace, member: &Path) -> bool {
        let skipped = workspace.exclude.iter();
        let mut skipped = skipped.filter_map(|skip| within(&self.directory.join(skip)));
        skipped.any(|skip| member.starts_with(skip))
    }
}

fn crate_name(written: &str) -> String {
    written.replace('-', "_")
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
