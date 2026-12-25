use crate::project_memory::cards::remove;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub(super) struct Relocation {
    pub from: PathBuf,
    pub to: PathBuf,
}
pub(super) struct Writing {
    pub path: PathBuf,
    pub text: String,
}
#[derive(Default)]
pub(super) struct Change {
    pub writes: Vec<Writing>,
    pub moves: Vec<Relocation>,
    pub removed: Vec<PathBuf>,
}

impl Change {
    pub fn paths(&self) -> Vec<PathBuf> {
        let written = self.writes.iter().map(|writing| &writing.path);
        let moved = self.moves.iter().flat_map(|moved| [&moved.from, &moved.to]);
        written.chain(moved).chain(&self.removed).cloned().collect()
    }
    pub fn apply(&self, root: &Path) -> Result<()> {
        for writing in &self.writes {
            let path = root.join(&writing.path);
            prepare(&path)?;
            fs::write(path, &writing.text)?;
        }
        for moved in &self.moves {
            let to = root.join(&moved.to);
            prepare(&to)?;
            fs::rename(fs::Move {
                from: &root.join(&moved.from),
                to: &to,
            })?;
        }
        for entry in &self.removed {
            remove(&root.join(entry))?;
        }
        Ok(())
    }
}
fn prepare(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}
