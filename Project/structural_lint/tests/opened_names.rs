use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const UNREAD: [&str; 3] = ["tests", "tree-sitter-rust", "target"];
const DECLARATIONS: [&str; 6] = ["struct", "enum", "trait", "type", "const", "static"];
const CALLABLE: [&str; 4] = ["fn ", "const fn ", "async fn ", "unsafe fn "];

pub(super) struct Sources(BTreeMap<PathBuf, String>);

impl Sources {
    pub fn read(directory: &Path) -> Self {
        let mut found = BTreeMap::new();
        for item in fs::read_dir(directory).unwrap() {
            let path = item.unwrap().path();
            let unread = UNREAD.iter().any(|name| path.ends_with(name));
            if unread {
                continue;
            }
            let nested = path.is_dir();
            if nested {
                found.extend(Self::read(&path).0);
                continue;
            }
            let rust = path.extension().is_some_and(|extension| extension == "rs");
            let source = rust || path.ends_with("Cargo.toml");
            if source {
                let text = fs::read_to_string(&path).unwrap();
                found.insert(path, text);
            }
        }
        Self(found)
    }
    pub fn manifests_without(&self, table: &str) -> Vec<&Path> {
        let manifests = self
            .0
            .iter()
            .filter(|(path, _)| path.ends_with("Cargo.toml"));
        let lacking = manifests.filter(|(_, text)| !text.contains(table));
        lacking.map(|(path, _)| path.as_path()).collect()
    }
    pub fn crate_wide(&self) -> Vec<String> {
        let mut found = Vec::new();
        for (path, text) in &self.0 {
            let lines = text.lines();
            let wide = lines.filter(|line| line.starts_with("pub(crate) "));
            let items = wide.filter(|line| !line.starts_with("pub(crate) mod "));
            found.extend(items.map(|line| format!("{} {line}", path.display())));
        }
        found
    }
    pub fn opened_without_need(&self) -> Vec<String> {
        let mut found = Vec::new();
        for (path, text) in self.0.iter().filter(|(path, _)| path.ends_with("mod.rs")) {
            let directory = path.parent().unwrap();
            let users = self.users(directory);
            let used = |name: &str| users.iter().any(|words| words.contains(&name));
            let needed = |name: &str| used(name) || self.exposes(directory, name);
            let unneeded = opened(text).into_iter().filter(|name| !needed(name));
            found.extend(unneeded.map(|name| format!("{} {name}", path.display())));
        }
        found
    }
    fn users(&self, directory: &Path) -> Vec<Vec<&str>> {
        let module = directory.file_name().unwrap().to_str().unwrap();
        let outside = self
            .0
            .iter()
            .filter(|(path, text)| !path.starts_with(directory) || text.contains("fn main() "));
        let users = outside.map(|(_, text)| words(text));
        users.filter(|words| words.contains(&module)).collect()
    }
    fn exposes(&self, directory: &Path, name: &str) -> bool {
        let files = self
            .0
            .iter()
            .filter(|(path, _)| path.starts_with(directory));
        let mut files = files.filter(|(path, _)| !path.ends_with("mod.rs"));
        let function = name.starts_with(char::is_lowercase);
        !function && files.any(|(_, text)| text.split("pub ").skip(1).any(|item| names(item, name)))
    }
}

fn words(text: &str) -> Vec<&str> {
    let part = |character: char| character.is_alphanumeric() || character == '_';
    let words = text.split(|character| !part(character));
    words.filter(|word| !word.is_empty()).collect()
}

fn opened(entry: &str) -> Vec<String> {
    let lines = entry.lines().filter(|line| !line.starts_with(['/', '#']));
    let lines = lines.collect::<Vec<_>>().join(" ");
    let statements = lines.split(';').map(str::trim);
    let mut names = Vec::new();
    for line in statements.filter_map(|line| line.strip_prefix("pub use ")) {
        let group = line.split_once('{').map_or(line, |(_, group)| group);
        let last = group.split(',').filter_map(|name| words(name).pop());
        names.extend(last.map(str::to_owned));
    }
    names
}

fn names(item: &str, name: &str) -> bool {
    let callable = CALLABLE.iter().any(|start| item.starts_with(start));
    let mut parts = if callable {
        item.split("{")
    } else {
        item.split("\n}")
    };
    let shown = words(parts.next().unwrap());
    let declared = DECLARATIONS.contains(&shown[0]) && shown[1] == name;
    !declared && shown.contains(&name)
}
