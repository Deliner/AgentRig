use std::path::{Component, Path, PathBuf};

const ENTRIES: [&str; 2] = ["mod.rs", "lib.rs"];

pub fn is_entry(file: &Path) -> bool {
    ENTRIES.iter().any(|entry| file.ends_with(entry))
}

pub fn folder(file: &Path) -> &Path {
    file.parent().unwrap_or(Path::new(""))
}

pub fn normal(path: &Path) -> PathBuf {
    path.components()
        .fold(PathBuf::new(), |mut whole, part| match part {
            Component::CurDir => whole,
            Component::ParentDir if whole.file_name().is_some() => {
                whole.pop();
                whole
            }
            Component::ParentDir
            | Component::Normal(_)
            | Component::Prefix(_)
            | Component::RootDir => {
                whole.push(part);
                whole
            }
        })
}
