// DECISION: D254
use crate::shared::paths::literal;
use crate::shared::project_model::{Route, RouteEvent};
use std::path::{Path, PathBuf};

// DECISION: D252
#[derive(Clone, Copy)]
pub enum Kind {
    Directory,
    File,
}

pub struct Area {
    pub prefix: PathBuf,
    pub kind: Kind,
}
impl Area {
    pub fn overlaps(&self, path: &Path) -> bool {
        path.starts_with(&self.prefix) || self.prefix.starts_with(path)
    }
}
fn area(pattern: &str) -> Area {
    let prefix = literal(pattern);
    let named = prefix == Path::new(pattern);
    let kind = if named { Kind::File } else { Kind::Directory };
    Area { prefix, kind }
}
impl Route {
    pub fn shell_areas(&self) -> impl Iterator<Item = Area> + '_ {
        let listens = self.events.contains(&RouteEvent::Shell);
        let patterns = listens.then_some(&self.include).into_iter().flatten();
        patterns.map(|pattern| area(pattern))
    }
}
