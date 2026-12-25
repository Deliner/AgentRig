// DECISION: D287
use crate::system_access::fs_with_context as fs;
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

const IGNORE_FILE: &str = ".gitignore";
const BARE_REPOSITORY: [&str; 3] = ["HEAD", "objects", "refs"];

pub(super) struct Removed {
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Default)]
pub(super) struct Removal {
    pub removed: Vec<Removed>,
    pub repositories: Vec<PathBuf>,
    pub busy: Vec<PathBuf>,
    pub failures: Vec<String>,
}

#[derive(Clone, Copy)]
pub(super) enum Care {
    Nothing,
    Files,
    Everything,
}

pub(super) fn remove_ignored(entries: &[PathBuf], care: &dyn Fn(&Path) -> Care) -> Removal {
    let mut sweep = Sweep {
        care,
        removal: Removal::default(),
    };
    for entry in entries {
        let guarding = ignore_file(entry);
        if guarding {
            continue;
        }
        if let Cleared::Gone(bytes) = sweep.clear(entry) {
            let path = entry.clone();
            sweep.removal.removed.push(Removed { path, bytes });
        }
    }
    sweep.removal
}

enum Cleared {
    Gone(u64),
    Remains,
}

struct Sweep<'a> {
    care: &'a dyn Fn(&Path) -> Care,
    removal: Removal,
}

impl Sweep<'_> {
    fn clear(&mut self, path: &Path) -> Cleared {
        let metadata = match fs::present(fs::symlink_metadata(path)) {
            Ok(Some(metadata)) => metadata,
            Ok(None) => return Cleared::Gone(0),
            Err(error) => return self.fail(error),
        };
        match (self.care)(path) {
            Care::Everything => Cleared::Remains,
            Care::Files | Care::Nothing if metadata.is_dir() => self.directory(path),
            Care::Files => Cleared::Remains,
            Care::Nothing => self.settle(fs::remove_file(path), metadata.len()),
        }
    }

    fn directory(&mut self, path: &Path) -> Cleared {
        let children = match listed(path) {
            Ok(children) => children,
            Err(error) => return self.fail(error),
        };
        let nested = repository(&children);
        if nested {
            self.removal.repositories.push(path.to_owned());
            return Cleared::Remains;
        }
        match locked(&children) {
            Ok(Some(_held)) => self.contents(path, children),
            Ok(None) => {
                self.removal.busy.push(path.to_owned());
                Cleared::Remains
            }
            Err(error) => self.fail(error),
        }
    }

    fn contents(&mut self, path: &Path, children: Vec<PathBuf>) -> Cleared {
        let (guards, others): (Vec<PathBuf>, Vec<PathBuf>) =
            children.into_iter().partition(|child| ignore_file(child));
        let mut cleared = Vec::new();
        let mut remains = false;
        for path in others {
            match self.clear(&path) {
                Cleared::Gone(bytes) => cleared.push(Removed { path, bytes }),
                Cleared::Remains => remains = true,
            }
        }
        let freed: u64 = cleared.iter().map(|removed| removed.bytes).sum();
        let outcome = if remains {
            Cleared::Remains
        } else {
            self.emptied(path, &guards)
        };
        match outcome {
            Cleared::Gone(bytes) => Cleared::Gone(freed + bytes),
            Cleared::Remains => {
                self.removal.removed.extend(cleared);
                Cleared::Remains
            }
        }
    }

    fn emptied(&mut self, path: &Path, guards: &[PathBuf]) -> Cleared {
        let mut bytes = 0_u64;
        for guard in guards {
            let Cleared::Gone(freed) = self.clear(guard) else {
                return Cleared::Remains;
            };
            bytes += freed;
        }
        self.settle(fs::remove_dir(path), bytes)
    }

    fn settle(&mut self, removal: fs::Result<()>, bytes: u64) -> Cleared {
        match removal {
            Ok(()) => Cleared::Gone(bytes),
            Err(error) => self.fail(error),
        }
    }

    fn fail(&mut self, error: fs::Error) -> Cleared {
        let failure = format!("{:#}", anyhow::Error::new(error));
        self.removal.failures.push(failure);
        Cleared::Remains
    }
}

fn ignore_file(path: &Path) -> bool {
    path.file_name() == Some(OsStr::new(IGNORE_FILE))
}

fn repository(children: &[PathBuf]) -> bool {
    let holds = |name: &str| {
        let name = Some(OsStr::new(name));
        children.iter().any(|child| child.file_name() == name)
    };
    holds(".git") || BARE_REPOSITORY.into_iter().all(holds)
}

fn locked(children: &[PathBuf]) -> fs::Result<Option<Vec<fs::File>>> {
    let mut held = Vec::new();
    for child in children {
        let lock = lock_name(child) && fs::symlink_metadata(child)?.is_file();
        if lock {
            let Some(file) = fs::try_lock(child)? else {
                return Ok(None);
            };
            held.push(file);
        }
    }
    Ok(Some(held))
}

fn lock_name(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.as_encoded_bytes().ends_with(b"lock"))
}

fn listed(path: &Path) -> fs::Result<Vec<PathBuf>> {
    fs::read_dir(path)?.map(|entry| Ok(entry?.path())).collect()
}
