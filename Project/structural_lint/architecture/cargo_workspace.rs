use super::{
    cargo_command::Tested,
    cargo_manifest::{Manifest, PackageDirectory, Workspace, within},
};
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use globset::{Glob, GlobMatcher};
use std::{
    collections::{BTreeSet, VecDeque},
    path::{Path, PathBuf},
};

pub(super) struct Package {
    pub directory: PathBuf,
    pub manifest: Manifest,
    pub neighbours: Vec<Neighbour>,
}

impl Package {
    fn is_named_by(&self, names: &[GlobMatcher]) -> bool {
        let package = self.manifest.package.as_ref();
        package.is_some_and(|package| names.iter().any(|name| name.is_match(&package.name)))
    }
}

pub(super) struct Neighbour {
    pub name: String,
    pub directory: PathBuf,
    pub alias: Option<String>,
}

pub(super) struct Found {
    pub joined: Vec<Package>,
    pub beside: Vec<Package>,
}

pub(super) struct Packages<'r> {
    root: &'r Path,
    base: &'r Path,
    top: PathBuf,
    workspace: Option<Workspace>,
}

impl<'r> Packages<'r> {
    pub fn around(package: PackageDirectory<'r>) -> Result<Self> {
        let PackageDirectory {
            root,
            directory: base,
        } = package;
        let own = Manifest::read(&root.join(base).join("Cargo.toml"))?;
        let named = own.package.and_then(|package| package.workspace);
        let named = named.and_then(|named| within(&base.join(named)));
        let start = named.unwrap_or_else(|| base.to_path_buf());
        for top in start.ancestors() {
            let packages = Self {
                root,
                base,
                top: top.to_path_buf(),
                workspace: workspace_in(&root.join(top))?,
            };
            let is_around = top == base || !packages.excludes(base);
            let is_found = packages.workspace.is_some() && is_around;
            if is_found {
                return Ok(packages);
            }
        }
        Ok(Self {
            root,
            base,
            top: base.to_path_buf(),
            workspace: None,
        })
    }

    pub fn found(&self) -> Result<Found> {
        let joined = self.joined()?;
        let beside = self.beside(&joined)?;
        Ok(Found { joined, beside })
    }

    fn joined(&self) -> Result<Vec<Package>> {
        let mut start = VecDeque::from([self.top.clone(), self.base.to_path_buf()]);
        if let Some(workspace) = &self.workspace {
            start.extend(self.listed(&workspace.members)?);
        }
        self.reached(start, &[], |directory| self.joins(directory))
    }

    fn beside(&self, joined: &[Package]) -> Result<Vec<Package>> {
        let neighbours = joined.iter().flat_map(|package| &package.neighbours);
        let start = neighbours.map(|neighbour| neighbour.directory.clone());
        self.reached(start.collect(), joined, |_| true)
    }

    pub fn tested<'p>(&self, tested: &Tested, found: &'p Found) -> Result<Vec<&'p Package>> {
        let Found { joined, beside } = found;
        Ok(match tested {
            Tested::AllBut(names) => {
                let packages = joined.iter();
                packages.filter(|each| !each.is_named_by(names)).collect()
            }
            Tested::Named(names) => {
                let packages = joined.iter().chain(beside);
                packages.filter(|each| each.is_named_by(names)).collect()
            }
            Tested::Default => self.default(joined)?,
        })
    }

    fn default<'p>(&self, joined: &'p [Package]) -> Result<Vec<&'p Package>> {
        let is_top = self.top == self.base;
        let workspace = is_top.then_some(self.workspace.as_ref()).flatten();
        let listed = workspace.and_then(|workspace| workspace.default_members.as_ref());
        let chosen = listed.map(|listed| self.listed(listed)).transpose()?;
        let own = joined.iter().find(|package| package.directory == self.base);
        let is_virtual = own.is_none_or(|own| own.manifest.package.is_none());
        let packages = joined.iter();
        let packages = packages.filter(|package| match &chosen {
            Some(chosen) => chosen.contains(&package.directory),
            None => is_virtual || package.directory == self.base,
        });
        Ok(packages.collect())
    }

    fn reached(
        &self,
        mut waiting: VecDeque<PathBuf>,
        known: &[Package],
        follows: impl Fn(&Path) -> bool,
    ) -> Result<Vec<Package>> {
        let known = known.iter().map(|package| package.directory.clone());
        let mut seen = BTreeSet::from_iter(known);
        let mut found = Vec::new();
        while let Some(directory) = waiting.pop_front() {
            let fresh = seen.insert(directory.clone());
            let written = self.root.join(&directory).join("Cargo.toml");
            let unread = fresh && written.is_file();
            if unread {
                let manifest = Manifest::read(&written)?;
                let neighbours = self.neighbours(&directory, &manifest);
                let next = neighbours.iter().map(|neighbour| &neighbour.directory);
                waiting.extend(next.filter(|next| follows(next)).cloned());
                found.push(Package {
                    directory,
                    manifest,
                    neighbours,
                });
            }
        }
        Ok(found)
    }

    fn neighbours(&self, directory: &Path, manifest: &Manifest) -> Vec<Neighbour> {
        let needed = manifest.needed();
        needed
            .filter_map(|(name, needed)| self.neighbour(directory, name, needed))
            .collect()
    }

    fn neighbour(&self, directory: &Path, name: &str, needed: &toml::Value) -> Option<Neighbour> {
        let inherited = needed.get("workspace").is_some();
        let (needed, directory) = match inherited {
            true => (
                self.workspace.as_ref()?.dependencies.get(name)?,
                self.top.as_path(),
            ),
            false => (needed, directory),
        };
        let path = needed.get("path")?.as_str()?;
        let renamed = needed.get("package").is_some();
        Some(Neighbour {
            name: name.to_owned(),
            directory: within(&directory.join(path))?,
            alias: renamed.then(|| name.to_owned()),
        })
    }

    fn joins(&self, member: &Path) -> bool {
        let is_inside = self.workspace.is_some() && member.starts_with(&self.top);
        is_inside && !self.excludes(member)
    }

    fn excludes(&self, member: &Path) -> bool {
        let under = |written: &[String]| {
            let mut written = written.iter().map(|path| within(&self.top.join(path)));
            written.any(|path| path.is_some_and(|path| member.starts_with(path)))
        };
        let workspace = self.workspace.as_ref();
        workspace.is_some_and(|it| under(&it.exclude) && !under(&it.members))
    }

    fn listed(&self, patterns: &[String]) -> Result<Vec<PathBuf>> {
        let mut found = Vec::new();
        for pattern in patterns {
            let mut paths = vec![self.top.clone()];
            for segment in pattern.split('/') {
                paths = expand(self.root, &paths, segment)?;
            }
            found.extend(paths.iter().filter_map(|path| within(path)));
        }
        found.retain(|member| !self.excludes(member));
        Ok(found)
    }
}

fn workspace_in(directory: &Path) -> Result<Option<Workspace>> {
    let manifest = directory.join("Cargo.toml");
    let is_there = manifest.is_file();
    let read = is_there.then(|| Manifest::read(&manifest)).transpose()?;
    Ok(read.and_then(|manifest| manifest.workspace))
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
