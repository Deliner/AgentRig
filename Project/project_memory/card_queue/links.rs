use super::change::{Relocation, Writing};
use super::open_queue::Queue;
use crate::project_config::runtime_records::mode;
use crate::project_memory::registry::Catalog;
use crate::settings_model::paths::globs;
use crate::settings_model::project_model::Mode;
use crate::structural_lint::targeting::file_discovery;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};

const OPENING: &str = "](";
const ENDINGS: [char; 3] = [')', '#', ' '];

struct Target<'a> {
    path: &'a str,
    rest: &'a str,
}
struct Page<'a> {
    root: &'a Path,
    file: &'a Path,
    placed: PathBuf,
    moves: &'a [Relocation],
}

pub(super) fn rewritten(queue: &Queue<'_>, moves: &[Relocation]) -> Result<Vec<Writing>> {
    let root = &queue.context.root;
    let mode = mode(queue.context)?;
    let mut writes = Vec::new();
    for file in documents(queue)? {
        let immutable = immutable(queue, &file, mode);
        if immutable {
            continue;
        }
        let Ok(text) = String::from_utf8(fs::read(root.join(&file))?) else {
            continue;
        };
        let page = Page {
            root,
            file: &file,
            placed: relocated(&file, moves),
            moves,
        };
        let moved = page.rewrite(&text)?;
        let changed = moved != text;
        if changed {
            writes.push(Writing {
                path: file,
                text: moved,
            });
        }
    }
    Ok(writes)
}
pub(super) fn pointing(queue: &Queue<'_>, entry: &Path) -> Result<Vec<String>> {
    let root = &queue.context.root;
    let mut found = Vec::new();
    let outside = documents(queue)?
        .into_iter()
        .filter(|file| !file.starts_with(entry));
    for file in outside {
        let Ok(text) = String::from_utf8(fs::read(root.join(&file))?) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            let mut targets = line.split(OPENING).skip(1).filter_map(local);
            let reaching = targets.any(|target| {
                reached(&file, target.path).is_some_and(|reached| reached.starts_with(entry))
            });
            if reaching {
                let place = index.saturating_add(1);
                found.push(format!("{}:{place}", file.display()));
            }
        }
    }
    Ok(found)
}
fn documents(queue: &Queue<'_>) -> Result<Vec<PathBuf>> {
    let runtime = &queue.context.config.paths.runtime;
    let excluded = globs(&[runtime.clone(), format!("{runtime}/**")])?;
    let files = file_discovery::maintained_files(&queue.context.root, &excluded)?;
    Ok(files
        .into_iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "md"))
        .collect())
}
// DECISION: D213
fn immutable(queue: &Queue<'_>, file: &Path, mode: Mode) -> bool {
    let memory = queue.shown_memory();
    let registered = Catalog::ALL.into_iter().any(|catalog| {
        let records = file.starts_with(memory.join(catalog.directory()));
        records || file == memory.join(catalog.index())
    });
    registered || queue.context.protection.closed_to_agents(file, mode)
}
impl Page<'_> {
    fn rewrite(&self, text: &str) -> Result<String> {
        let mut parts = text.split(OPENING);
        let mut result = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            result.push_str(OPENING);
            let Some(target) = local(part) else {
                result.push_str(part);
                continue;
            };
            match self.retargeted(target.path)? {
                Some(path) => result.push_str(&path),
                None => result.push_str(target.path),
            }
            result.push_str(target.rest);
        }
        Ok(result)
    }
    fn retargeted(&self, written: &str) -> Result<Option<String>> {
        let Some(reached_before) = reached(self.file, written) else {
            return Ok(None);
        };
        let present = fs::try_exists(self.root.join(&reached_before))?;
        let wanted = relocated(&reached_before, self.moves);
        let kept = reached(&self.placed, written).as_ref() == Some(&wanted);
        let rewritable = present && !kept;
        Ok(rewritable.then(|| self.relative(&wanted)))
    }
    fn relative(&self, target: &Path) -> String {
        let parent = self.placed.parent().into_iter();
        let from: Vec<_> = parent.flat_map(Path::components).collect();
        let to: Vec<_> = target.components().collect();
        let shared = from
            .iter()
            .zip(&to)
            .take_while(|(left, right)| left == right)
            .count();
        let up = from.iter().skip(shared).map(|_| "..".into());
        let down = to
            .iter()
            .skip(shared)
            .map(|part| part.as_os_str().to_string_lossy());
        let parts: Vec<Cow<'_, str>> = up.chain(down).collect();
        parts.join("/")
    }
}
fn local(part: &str) -> Option<Target<'_>> {
    let closed = part.contains(')');
    let end = part.find(ENDINGS)?;
    let (path, rest) = part.split_at_checked(end)?;
    let external = path.contains(':') || path.starts_with('/');
    let named = closed && !path.is_empty();
    let kept = named && !external;
    kept.then_some(Target { path, rest })
}
fn reached(file: &Path, written: &str) -> Option<PathBuf> {
    let mut found = file.parent()?.to_path_buf();
    for component in Path::new(written).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                let left = found.pop();
                left.then_some(())?;
            }
            Component::Normal(name) => found.push(name),
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(found)
}
fn relocated(path: &Path, moves: &[Relocation]) -> PathBuf {
    let moved = moves.iter().find_map(|moved| {
        let rest = path.strip_prefix(&moved.from).ok()?;
        let whole = rest.as_os_str().is_empty();
        Some(if whole {
            moved.to.clone()
        } else {
            moved.to.join(rest)
        })
    });
    moved.unwrap_or_else(|| path.to_path_buf())
}
