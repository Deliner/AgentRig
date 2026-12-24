// DECISION: D254
use crate::settings_model::paths::literal;
use crate::settings_model::project_model::{Kind, Route, RouteEvent};
use std::path::{Path, PathBuf};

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
pub fn shell_areas(route: &Route) -> impl Iterator<Item = Area> + '_ {
    let listens = route.events.contains(&RouteEvent::Shell);
    let patterns = listens.then_some(&route.include).into_iter().flatten();
    patterns.map(|pattern| area(pattern))
}
