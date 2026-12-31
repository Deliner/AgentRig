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
        let named = own.named_workspace(base);
        let start = named.unwrap_or_else(|| base.to_path_buf());
        for top in start.ancestors() {
            let packages = Self {
                root,
                base,
                top: top.to_path_buf(),
                workspace: manifest_in(&root.join(top))?.and_then(|manifest| manifest.workspace),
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
        let mut start = VecDeque::from([self.top.clone()]);
        if let Some(workspace) = &self.workspace {
            start.extend(self.listed(&workspace.members)?);
        }
        self.reached(start, &[], |directory| self.joins(directory))
    }

    fn beside(&self, joined: &[Package]) -> Result<Vec<Package>> {
        let neighbours = joined.iter().flat_map(|package| &package.neighbours);
        let start = neighbours.map(|neighbour| neighbour.directory.clone());
        self.reached(start.collect(), joined, |_| Ok(true))
    }

    pub fn tested<'p>(&self, tested: &Tested, found: &'p Found) -> Result<Vec<&'p Package>> {
        let Found { joined, beside } = found;
        Ok(match tested {
            Tested::AllBut(names) => {
                let packages = joined.iter();
                packages.filter(|each| !each.is_named_by(names)).collect()
            }
            Tested::Named(names) => {
                let exact = names
                    .iter()
                    .filter(|name| !is_a_pattern(name.glob().glob()));
                let exact = Vec::from_iter(exact.cloned());
                let beside = beside.iter().filter(|each| each.is_named_by(&exact));
                let joined = joined.iter().filter(|each| each.is_named_by(names));
                joined.chain(beside).collect()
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
        follows: impl Fn(&Path) -> Result<bool>,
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
                let neighbours = self.neighbours(&directory, &manifest)?;
                for neighbour in &neighbours {
                    let next = follows(&neighbour.directory)?;
                    waiting.extend(next.then(|| neighbour.directory.clone()));
                }
                found.push(Package {
                    directory,
                    manifest,
                    neighbours,
                });
            }
        }
        Ok(found)
    }

    fn neighbours(&self, directory: &Path, manifest: &Manifest) -> Result<Vec<Neighbour>> {
        let root = self.root;
        let inherits = manifest.needed().any(|(_, needed)| is_inherited(needed));
        let around = inherits.then(|| Packages::around(PackageDirectory { root, directory }));
        let around = around.transpose()?;
        let around = around.as_ref().unwrap_or(self);
        let needed = manifest.needed();
        let found = needed.filter_map(|(name, needed)| around.neighbour(directory, name, needed));
        Ok(found.collect())
    }

    fn neighbour(&self, directory: &Path, name: &str, needed: &toml::Value) -> Option<Neighbour> {
        let (needed, directory) = match is_inherited(needed) {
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

    fn joins(&self, member: &Path) -> Result<bool> {
        let Some(_) = &self.workspace else {
            return Ok(false);
        };
        let is_inside = member.starts_with(&self.top);
        if is_inside {
            return Ok(!self.excludes(member));
        }
        let manifest = manifest_in(&self.root.join(member))?;
        let named = manifest.and_then(|manifest| manifest.named_workspace(member));
        Ok(named.is_some_and(|named| named == self.top))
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

fn manifest_in(directory: &Path) -> Result<Option<Manifest>> {
    let manifest = directory.join("Cargo.toml");
    let is_there = manifest.is_file();
    is_there.then(|| Manifest::read(&manifest)).transpose()
}

fn is_inherited(needed: &toml::Value) -> bool {
    needed.get("workspace").is_some()
}

fn is_a_pattern(written: &str) -> bool {
    written.contains(['*', '?', '['])
}

fn expand(root: &Path, paths: &[PathBuf], segment: &str) -> Result<Vec<PathBuf>> {
    let recursive = segment == "**";
    if recursive {
        return descendants(root, paths);
    }
    let literal = !is_a_pattern(segment);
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
