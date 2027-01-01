use anyhow::Result;
use base_db::{
    CrateBuilderId, CrateDisplayName, CrateGraphBuilder, CrateName, CrateOrigin,
    CrateWorkspaceData, DependencyBuilder, Env, FileSet, SourceRoot, TargetKind, VfsPath,
    target::TargetLoadError,
};
use cfg::CfgOptions;
use ide_db::RootDatabase;
use span::{Edition, FileId};
use triomphe::Arc;

const TOOLCHAIN: semver::Version = semver::Version::new(1, 100, 0);
const HOME: &str = "/";

pub(super) struct Described<'n> {
    pub name: &'n str,
    pub root: FileId,
    pub edition: Edition,
    pub cfg: CfgOptions,
    pub origin: CrateOrigin,
    pub target: TargetKind,
}

#[derive(Clone, Copy)]
pub(super) enum Names {
    WithPrelude,
    Alone,
}

pub(super) enum Joined {
    Linked,
    ACircle,
}

pub(super) struct SourceText {
    pub paths: Vec<VfsPath>,
    pub text: String,
}

pub(super) struct Graph {
    crates: CrateGraphBuilder,
    change: hir::ChangeWithProcMacros,
    folders: Vec<SourceRoot>,
    files: u32,
    home: Arc<paths::AbsPathBuf>,
    workspace: Arc<CrateWorkspaceData>,
}

impl Graph {
    pub fn new() -> Result<Self> {
        let home = paths::AbsPathBuf::try_from(HOME)
            .map_err(|path| anyhow::anyhow!("{path} is no root folder"))?;
        Ok(Self {
            crates: CrateGraphBuilder::default(),
            change: hir::ChangeWithProcMacros::default(),
            folders: Vec::new(),
            files: 0,
            home: Arc::new(home),
            workspace: Arc::new(CrateWorkspaceData {
                target: Err(TargetLoadError::from("no target")),
                toolchain: Some(TOOLCHAIN),
            }),
        })
    }

    pub fn file(&mut self, folder: &mut FileSet, source: SourceText) -> FileId {
        let file = FileId::from_raw(self.files);
        self.files += 1;
        for path in source.paths {
            folder.insert(file, path);
        }
        self.change.change_file(file, Some(source.text));
        file
    }

    pub fn own_folder(&mut self, folder: FileSet) {
        self.folders.push(SourceRoot::new_local(folder));
    }

    pub fn stand_in(&mut self, source: SourceText) -> FileId {
        let mut folder = FileSet::default();
        let file = self.file(&mut folder, source);
        self.folders.push(SourceRoot::new_library(folder));
        file
    }

    pub fn add(&mut self, described: Described<'_>) -> CrateBuilderId {
        let Described {
            name,
            root,
            edition,
            cfg,
            origin,
            target,
        } = described;
        self.crates.add_crate_root(
            root,
            edition,
            Some(CrateDisplayName::from_canonical_name(name)),
            None,
            cfg,
            None,
            Env::default(),
            origin,
            Vec::new(),
            target,
            self.home.clone(),
            self.workspace.clone(),
        )
    }

    pub fn depend(&mut self, user: CrateBuilderId, on: &Dependency<'_>) -> Result<Joined> {
        let name =
            CrateName::new(on.name).map_err(|name| anyhow::anyhow!("`{name}` names no crate"))?;
        let dependency = match on.names {
            Names::WithPrelude => DependencyBuilder::with_prelude(name, on.id, true, true),
            Names::Alone => DependencyBuilder::new(name, on.id),
        };
        Ok(match self.crates.add_dep(user, dependency) {
            Ok(()) => Joined::Linked,
            Err(_) => Joined::ACircle,
        })
    }

    pub fn database(self) -> RootDatabase {
        let mut change = self.change;
        change.set_roots(self.folders);
        change.set_crate_graph(self.crates);
        let mut database = RootDatabase::new(None);
        database.apply_change(change);
        database
    }
}

#[derive(Clone)]
pub(super) struct Dependency<'n> {
    pub name: &'n str,
    pub id: CrateBuilderId,
    pub names: Names,
}
