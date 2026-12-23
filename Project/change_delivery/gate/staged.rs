// DECISION: D160
// DECISION: D161
// DECISION: D283
use crate::shared::project_model::{self, Context};
use crate::shared::{
    fs_with_context as fs,
    vcs::{Entry, FileKind, Repository},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

#[derive(Default, Deserialize, Serialize)]
struct Stamps {
    conditions: Conditions,
    files: BTreeMap<String, Stamp>,
}

#[derive(Default, Deserialize, PartialEq, Serialize)]
struct Conditions {
    tree: PathBuf,
    links_and_attributes: BTreeMap<String, String>,
}

#[derive(Deserialize, Serialize)]
struct Stamp {
    object: String,
    modified: fs::Modified,
}

pub(super) struct Export {
    directory: TempDir,
    entries: BTreeMap<String, Entry>,
}

impl Export {
    pub(super) fn path(&self) -> &Path {
        self.directory.path()
    }
}

pub(super) struct Staged {
    _tree: TempDir,
    _lock: fs::File,
    manifest: PathBuf,
    stamps: Stamps,
}

impl Staged {
    pub(super) fn record(self) -> Result<()> {
        fs::write(&self.manifest, serde_json::to_vec(&self.stamps)?)?;
        Ok(())
    }
}

pub(super) fn export(root: &Path) -> Result<Export> {
    let repository = Repository::require(root, "index export")?;
    let tree = repository.staged_tree()?;
    let directory = repository.export(&tree)?;
    ensure!(
        directory.path().join(project_model::FILE).is_file(),
        "stage {} before checking the index",
        project_model::FILE
    );
    let entries = repository.tree(&tree)?;
    Ok(Export { directory, entries })
}

pub(super) fn reuse(export: Export, context: &mut Context) -> Result<Staged> {
    let directory = context.runtime.join("staged");
    fs::create_dir_all(&directory)?;
    let lock = fs::lock(directory.join("lock"))?;
    let manifest = directory.join("stamps.json");
    let previous = taken(&manifest)?;
    let tree = placed(&previous.conditions.tree, export.directory)?;
    let runtime = context.runtime.clone();
    let caller = context.caller.clone();
    *context = Context {
        runtime,
        caller,
        ..crate::project_config::settings_load::load(tree.path())?
    };
    let conditions = Conditions {
        tree: context.root.clone(),
        links_and_attributes: links_and_attributes(&export.entries),
    };
    let same_conditions = conditions == previous.conditions;
    let earlier = if same_conditions {
        previous.files
    } else {
        BTreeMap::new()
    };
    let files = stamped(export.entries, &context.root, &earlier)?;
    let stamps = Stamps { conditions, files };
    context.cargo_target = Some(directory.join("target"));
    Ok(Staged {
        _tree: tree,
        _lock: lock,
        manifest,
        stamps,
    })
}

fn links_and_attributes(entries: &BTreeMap<String, Entry>) -> BTreeMap<String, String> {
    let deciding = entries.iter().filter(|(path, entry)| match entry.kind {
        FileKind::Symlink => true,
        FileKind::File | FileKind::Executable => Path::new(path).ends_with(".gitattributes"),
        FileKind::Submodule => false,
    });
    deciding
        .map(|(path, entry)| (path.clone(), entry.object.clone()))
        .collect()
}

fn stamped(
    entries: BTreeMap<String, Entry>,
    tree: &Path,
    earlier: &BTreeMap<String, Stamp>,
) -> Result<BTreeMap<String, Stamp>> {
    let now = fs::Modified::now();
    let mut files = BTreeMap::new();
    for (path, entry) in entries {
        let stamped = match entry.kind {
            FileKind::File | FileKind::Executable => true,
            FileKind::Symlink | FileKind::Submodule => false,
        };
        if stamped {
            let unchanged = earlier
                .get(&path)
                .filter(|stamp| stamp.object == entry.object);
            let modified = unchanged.map_or(now, |stamp| stamp.modified);
            fs::set_modified(tree.join(&path), modified)?;
            let object = entry.object;
            files.insert(path, Stamp { object, modified });
        }
    }
    Ok(files)
}

fn taken(manifest: &Path) -> Result<Stamps> {
    let Some(bytes) = fs::present(fs::read(manifest))? else {
        return Ok(Stamps::default());
    };
    fs::remove_file(manifest)?;
    Ok(serde_json::from_slice(&bytes).unwrap_or_default())
}

fn placed(recorded: &Path, export: TempDir) -> Result<TempDir> {
    let named = recorded.file_name().and_then(|name| {
        let mut builder = tempfile::Builder::new();
        builder.prefix(name).rand_bytes(0).tempdir().ok()
    });
    let tree = match named {
        Some(tree) => tree,
        None => tempfile::Builder::new()
            .prefix("agentrig-staged-")
            .tempdir()?,
    };
    let from = export.path();
    let to = tree.path();
    fs::rename(fs::Move { from, to })?;
    // DECISION: D161 disabled-raii
    let _moved = export.keep();
    Ok(tree)
}
