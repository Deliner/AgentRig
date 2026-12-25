use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const UNREAD: [&str; 3] = ["tests", "tree-sitter-rust", "target"];
const DECLARATIONS: [&str; 6] = ["struct", "enum", "trait", "type", "const", "static"];
const CALLABLE: [&str; 4] = ["fn ", "const fn ", "async fn ", "unsafe fn "];
const LEADING: [&str; 6] = ["pub", "fn", "async", "unsafe", "mut", "impl"];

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
        for (path, text) in &self.0 {
            let opened = opened(text);
            let entry = path.ends_with("mod.rs") || path.ends_with("lib.rs");
            if entry {
                let used = self.used(path, &opened);
                let shown = self.shown(path.parent().unwrap(), &opened);
                let unneeded = opened
                    .iter()
                    .filter(|item| !used.contains(item.name) && !shown.contains(item.source));
                found.extend(unneeded.map(|item| format!("{} {}", path.display(), item.name)));
            }
        }
        found
    }
    fn used(&self, entry: &Path, opened: &[Opened<'_>]) -> BTreeSet<&str> {
        let directory = entry.parent().unwrap();
        let parent = directory.parent().unwrap();
        let module = directory.file_name().unwrap().to_str().unwrap();
        let above = parent.file_name().unwrap().to_str().unwrap();
        let library = entry.ends_with("lib.rs");
        let mut used = BTreeSet::new();
        for (path, text) in &self.0 {
            let inside = path.starts_with(directory);
            let near = library || path.starts_with(parent) || words(text).contains(&above);
            let program = inside && text.contains("fn main() ");
            let outside = near && !inside;
            if program {
                used.extend(
                    opened
                        .iter()
                        .flat_map(|item| reached(text, item.file, module)),
                );
            } else if outside {
                used.extend(reached(text, module, above));
            }
        }
        used
    }
    fn shown(&self, directory: &Path, opened: &[Opened<'_>]) -> BTreeSet<&str> {
        let files = self.0.iter();
        let inside = files.filter(|(path, _)| path.starts_with(directory));
        let mut shown = BTreeSet::new();
        for item in inside.flat_map(|(_, text)| items(text)) {
            let owner = owner(item);
            let public = opened.iter().any(|name| name.source == owner);
            if public {
                let types = signatures(item).filter(|word| word.starts_with(char::is_uppercase));
                shown.extend(types.filter(|word| *word != owner));
            }
        }
        shown
    }
}

struct Opened<'a> {
    file: &'a str,
    source: &'a str,
    name: &'a str,
}

fn words(text: &str) -> Vec<&str> {
    let words = text.split(|character| !part(character));
    words.filter(|word| !word.is_empty()).collect()
}

fn part(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn opened(entry: &str) -> Vec<Opened<'_>> {
    let mut found = Vec::new();
    for (_, line) in occurrences(entry, "pub use ") {
        let line = line.split(';').next().unwrap();
        let file = words(line)[0];
        let group = line.split_once('{').map_or(line, |(_, group)| group);
        for path in group.split(',') {
            let path = path.split(" as ").filter_map(last);
            let sides: Vec<&str> = path.collect();
            let named = sides.first().zip(sides.last());
            found.extend(named.map(|(source, name)| Opened { file, source, name }));
        }
    }
    found
}

fn last(path: &str) -> Option<&str> {
    let glob = path.contains('*');
    if glob { Some("*") } else { words(path).pop() }
}

fn reached<'a>(text: &'a str, module: &str, above: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    for name in called(text, module, above) {
        for rest in placed(text, &format!("{name}::"), above) {
            let group = rest.starts_with('{');
            let path = if group {
                enclosed(rest, ['{', '}'])
            } else {
                rest.split(|character| !part(character)).next().unwrap()
            };
            found.extend(words(path));
        }
    }
    found
}

fn called<'a>(text: &'a str, module: &'a str, above: &str) -> Vec<&'a str> {
    let renamed = [format!("{module} as "), format!("{module}::{{self as ")];
    let renamed = renamed.iter().flat_map(|start| placed(text, start, above));
    let renamed = renamed.map(|rest| words(rest)[0]);
    renamed.chain([module]).collect()
}

fn placed<'a>(text: &'a str, start: &str, above: &str) -> Vec<&'a str> {
    let parents = [above, "crate", "self", "super"];
    let found = occurrences(text, start).into_iter().filter(|(before, _)| {
        let parent = parent(before);
        parent.is_none_or(|parent| parents.contains(&parent))
    });
    found.map(|(_, rest)| rest).collect()
}

fn parent(before: &str) -> Option<&str> {
    let statement = before.rsplit(';').next().unwrap();
    let direct = statement.ends_with("::");
    let path = if direct {
        statement
    } else {
        grouped(statement)?
    };
    path.strip_suffix("::")?
        .rsplit(|character| !part(character))
        .next()
}

fn grouped(statement: &str) -> Option<&str> {
    let mut closed = 0_usize;
    let mut characters = statement.char_indices().rev();
    let open = characters.find(|(_, character)| match character {
        '}' => {
            closed += 1;
            false
        }
        '{' if closed == 0 => true,
        '{' => {
            closed -= 1;
            false
        }
        _ => false,
    });
    open.map(|(index, _)| statement.split_at(index).0)
}

fn occurrences<'a>(text: &'a str, start: &str) -> Vec<(&'a str, &'a str)> {
    let found = text.match_indices(start).map(|(index, _)| {
        let (before, rest) = text.split_at(index);
        (before, rest.split_at(start.len()).1)
    });
    found
        .filter(|(before, _)| !before.ends_with(part))
        .collect()
}

fn enclosed(text: &str, pair: [char; 2]) -> &str {
    let mut depth = 0_usize;
    let end = text.char_indices().find(|(_, character)| {
        depth += usize::from(*character == pair[0]);
        depth -= usize::from(*character == pair[1]);
        depth == 0
    });
    text.split_at(end.map_or(text.len(), |(index, _)| index)).0
}

fn items(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    for (index, _) in text.match_indices('\n') {
        let next = text.split_at(index + 1).1;
        let begins = next.starts_with(char::is_alphabetic) && !next.starts_with("where");
        if begins {
            found.push(text.split_at(index + 1).0.split_at(start).1);
            start = index + 1;
        }
    }
    found.push(text.split_at(start).1);
    found
}

fn owner(item: &str) -> &str {
    let header = item.split(['{', ';']).next().unwrap();
    let generic = header
        .strip_prefix("impl")
        .filter(|rest| rest.starts_with('<'));
    let header = generic.map_or(header, |rest| {
        rest.split_at(enclosed(rest, ['<', '>']).len()).1
    });
    let own = header.rsplit(" for ").next().unwrap();
    let mut words = words(own).into_iter();
    let name = words.find(|word| !LEADING.contains(word) && !DECLARATIONS.contains(word));
    name.unwrap_or_default()
}

fn signatures(item: &str) -> impl Iterator<Item = &str> {
    let public = item.split("pub ").skip(1).map(signature);
    let associated = item.split("\n    type ").skip(1);
    let associated = associated.map(|line| line.split(';').next().unwrap());
    public.chain(associated).flat_map(words)
}

fn signature(item: &str) -> &str {
    let kind = words(item)[0];
    let callable = CALLABLE.iter().any(|start| item.starts_with(start));
    let structure = kind == "struct";
    let whole = ["enum", "trait"].contains(&kind);
    let valued = DECLARATIONS.contains(&kind);
    let ends: &[&str] = if callable {
        &["{"]
    } else if structure {
        &["{", "(", ";"]
    } else if whole {
        &["\n}"]
    } else if valued {
        &[";"]
    } else {
        &[",\n", ");"]
    };
    let shortest = ends.iter().map(|end| item.split(end).next().unwrap());
    shortest.min_by_key(|part| part.len()).unwrap()
}
