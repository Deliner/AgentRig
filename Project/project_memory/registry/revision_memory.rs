use crate::settings_model::project_model::{Context, FILE};
use crate::system_access::vcs::{Entry, Repository};
use anyhow::{Context as _, Result};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::Path,
};

pub(super) struct Snapshot<'a> {
    repository: &'a Repository<'a>,
    tree: BTreeMap<String, Entry>,
    memory: String,
    read: HashMap<String, String>,
}

impl<'a> Snapshot<'a> {
    pub(super) fn load(
        context: &Context,
        repository: &'a Repository<'a>,
        revision: &str,
    ) -> Result<Self> {
        let tree = repository.tree(revision)?;
        let memory = directory(context, repository, revision, &tree)?;
        Ok(Self {
            repository,
            tree,
            memory,
            read: HashMap::new(),
        })
    }

    pub(super) fn path(&self, name: &str) -> String {
        format!("{}/{name}", self.memory)
    }

    pub(super) fn names(&self, directory: &str) -> BTreeSet<String> {
        let prefix = format!("{}/", self.path(directory));
        let inside = self
            .tree
            .keys()
            .filter_map(|path| path.strip_prefix(&prefix));
        inside
            .map(|path| path.split_once('/').map_or(path, |(name, _)| name))
            .map(str::to_owned)
            .collect()
    }

    pub(super) fn read_ahead(&mut self, paths: &[String]) -> Result<()> {
        let unread: BTreeMap<&String, &str> = paths
            .iter()
            .filter(|path| !self.read.contains_key(*path))
            .filter_map(|path| Some((path, self.tree.get(path)?.object.as_str())))
            .collect();
        let objects: Vec<&str> = unread.values().copied().collect();
        let mut texts = Vec::new();
        self.repository.blobs(&objects, |bytes| {
            texts.push(String::from_utf8(bytes)?);
            Ok(())
        })?;
        let read = unread.into_keys().cloned().zip(texts);
        self.read.extend(read);
        Ok(())
    }

    pub(super) fn text(&mut self, path: &str) -> Result<Option<String>> {
        self.read_ahead(&[path.to_owned()])?;
        Ok(self.read.get(path).cloned())
    }
}

fn read(repository: &Repository<'_>, revision: &str, path: &Path) -> Result<String> {
    let bytes = repository
        .read(revision, path)
        .with_context(|| format!("cannot read committed memory {}", path.display()))?;
    Ok(String::from_utf8(bytes)?)
}

fn directory(
    context: &Context,
    repository: &Repository<'_>,
    revision: &str,
    tree: &BTreeMap<String, Entry>,
) -> Result<String> {
    let configured = tree.contains_key(FILE);
    if configured {
        let prior: serde_json::Value = crate::settings_model::strict_yaml::decode(&read(
            repository,
            revision,
            Path::new(FILE),
        )?)
        .with_context(|| format!("committed {FILE}"))?;
        let named = prior["paths"]["memory"]
            .as_str()
            .context("committed paths.memory required")?;
        return Ok(stored(tree, named));
    }
    Ok(context.config.paths.memory.clone())
}

fn stored(tree: &BTreeMap<String, Entry>, named: &str) -> String {
    let parts: Vec<&str> = named
        .split('/')
        .filter(|part| !matches!(*part, "" | "."))
        .collect();
    let named = parts.join("/");
    let exact = tree.keys().any(|path| Path::new(path).starts_with(&named));
    if exact {
        return named;
    }
    let folded = named.to_lowercase();
    let otherwise_cased = tree.keys().find_map(|path| {
        let (directory, rest) = path.split_at_checked(named.len())?;
        let same = rest.starts_with('/') && directory.to_lowercase() == folded;
        same.then(|| directory.to_owned())
    });
    otherwise_cased.unwrap_or(named)
}
