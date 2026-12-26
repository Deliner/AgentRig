// DECISION: D189
use crate::project_config;
use crate::tests::{git, invoke, repository, write};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const SERVICE: &str = ".agentrig";
const COMPARED: [&str; 5] = [SERVICE, "justfile", "just", ".codex", ".claude"];
const LISTED: &str = include_str!("rig_differences.yaml");
const PERSONAL_SETTINGS: &str = "settings.local.json";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listed {
    reason: String,
    at: Vec<Vec<String>>,
}

fn consumer() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    git(&root, &["init", "-q", "-b", "master"]);
    git(&root, &["remote", "add", "origin", "../origin.git"]);
    let manifest = "Project/Cargo.toml";
    fs::create_dir_all(root.join("Project")).unwrap();
    fs::copy(repository().join(manifest), root.join(manifest)).unwrap();
    let lint = fs::read(repository().join(".agentrig/lint.yaml")).unwrap();
    let lint: Value = serde_yaml_ng::from_slice(&lint).unwrap();
    let rules = lint["rules"].as_array().unwrap().iter();
    let architecture = rules.into_iter().find(|rule| rule["id"] == "architecture");
    for crate_root in architecture.unwrap()["architecture"]["rust_roots"]
        .as_array()
        .unwrap()
    {
        write(&root, crate_root.as_str().unwrap(), "");
    }
    for selected in ["README.md", ".cargo/config.toml"] {
        write(&root, selected, "");
    }
    let args = [
        "init",
        "--key",
        "RIG",
        "--language",
        "rust",
        "--base",
        "master",
    ];
    let initialized = invoke(&root, &args);
    assert_eq!(initialized.code, Some(0), "{}", initialized.output());
    (temp, root)
}

fn content(path: &Path) -> Value {
    let bytes = fs::read(path).unwrap();
    let binary = str::from_utf8(&bytes).is_err();
    if binary {
        return bytes.into_iter().map(char::from).collect::<String>().into();
    }
    let lines = bytes.split_inclusive(|byte| *byte == b'\n');
    lines.map(|line| line.escape_ascii().to_string()).collect()
}

fn node(path: &Path) -> Value {
    let metadata = fs::symlink_metadata(path).unwrap();
    let link = metadata.is_symlink();
    if link {
        let target = fs::read_link(path).unwrap();
        return Value::from(format!("link {}", target.display()));
    }
    let file = metadata.is_file();
    if file {
        return content(path);
    }
    let entries = fs::read_dir(path).unwrap().map(|entry| entry.unwrap());
    let named = entries.map(|entry| {
        (
            entry.file_name().to_string_lossy().into(),
            node(&entry.path()),
        )
    });
    Value::Object(named.collect())
}

fn normalize_modules(root: &Path, service: &mut Map<String, Value>) {
    let config = crate::project_config::settings_load::load(root)
        .unwrap()
        .config;
    let loaded = crate::project_config::settings_load::files(&config).unwrap();
    for (name, module) in service {
        let settings = name.ends_with(".yaml") && module.is_array();
        if settings {
            let path = format!("{SERVICE}/{name}");
            let normalized = loaded.iter().find(|file| file.path == path);
            let source = normalized.map_or_else(
                || fs::read_to_string(root.join(&path)).unwrap(),
                |file| file.source.clone(),
            );
            *module = serde_yaml_ng::from_str(&source).unwrap();
        }
    }
}

fn setup(root: &Path) -> Value {
    let present = COMPARED
        .into_iter()
        .filter(|name| fs::symlink_metadata(root.join(name)).is_ok());
    let mut tree: Map<String, Value> = present
        .map(|name| (name.into(), node(&root.join(name))))
        .collect();
    if let Some(Value::Object(claude)) = tree.get_mut(".claude") {
        claude.remove(PERSONAL_SETTINGS);
    }
    normalize_modules(root, tree[SERVICE].as_object_mut().unwrap());
    Value::Object(tree)
}

fn scalar(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

fn keyed(items: &[Value]) -> Option<Map<String, Value>> {
    let ids = items
        .iter()
        .map(|item| Some((scalar(item.get("id")?), item.clone())));
    ids.collect()
}

fn compare_lists(at: &[String], rig: &[Value], init: &[Value], found: &mut Vec<Vec<String>>) {
    let records = rig.iter().chain(init).all(Value::is_object);
    if records {
        let index = |items: &[Value]| -> Map<String, Value> {
            keyed(items).unwrap_or_else(|| {
                items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| (i.to_string(), item.clone()))
                    .collect()
            })
        };
        return compare(
            at,
            &Value::Object(index(rig)),
            &Value::Object(index(init)),
            found,
        );
    }
    let (only_rig, shared_rig): (Vec<_>, Vec<_>) =
        rig.iter().partition(|item| !init.contains(item));
    let (only_init, shared_init): (Vec<_>, Vec<_>) =
        init.iter().partition(|item| !rig.contains(item));
    let reordered = shared_rig != shared_init;
    if reordered {
        found.push(at.to_vec());
    }
    let extra = only_rig.into_iter().chain(only_init);
    found.extend(extra.map(|item| [at, &[scalar(item)]].concat()));
}

fn compare(at: &[String], rig: &Value, init: &Value, found: &mut Vec<Vec<String>>) {
    match (rig, init) {
        (Value::Object(rig), Value::Object(init)) => {
            for key in rig
                .keys()
                .chain(init.keys().filter(|key| !rig.contains_key(*key)))
            {
                let path = [at, &[key.clone()]].concat();
                match (rig.get(key), init.get(key)) {
                    (Some(rig), Some(init)) => compare(&path, rig, init, found),
                    _ => found.push(path),
                }
            }
        }
        (Value::Array(rig), Value::Array(init)) => compare_lists(at, rig, init, found),
        _ => {
            let differ = rig != init;
            if differ {
                found.push(at.to_vec());
            }
        }
    }
}

fn uncovered<'a>(paths: &'a [Vec<String>], prefixes: &[&Vec<String>]) -> Vec<String> {
    let covered = |path: &&'a Vec<String>| prefixes.iter().any(|prefix| path.starts_with(prefix));
    let open = paths.iter().filter(|path| !covered(path));
    open.map(|path| path.join(" / ")).collect()
}

fn listed() -> Vec<Listed> {
    serde_yaml_ng::from_str(LISTED).unwrap()
}

fn differences(rig: &Path, init: &Path) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    compare(&[], &setup(rig), &setup(init), &mut found);
    found
}

fn unexplained(found: &[Vec<String>]) -> Vec<String> {
    let listed = listed();
    let prefixes: Vec<_> = listed.iter().flat_map(|entry| &entry.at).collect();
    uncovered(found, &prefixes)
}

// INVARIANT: I023
#[test]
fn init_matches_the_rig_setup_except_listed_differences() {
    let (_temp, root) = consumer();
    let found = differences(repository(), &root);
    let unexplained = unexplained(&found);
    assert!(
        unexplained.is_empty(),
        "differences missing from rig_differences.yaml: {unexplained:#?}"
    );
    let listed = listed();
    let reasoned = listed.iter().all(|entry| !entry.reason.trim().is_empty());
    assert!(reasoned, "every listed difference needs its reason");
    let prefixes = listed.iter().flat_map(|entry| &entry.at);
    let unused = prefixes.filter(|prefix| !found.iter().any(|path| path.starts_with(prefix)));
    let unused: Vec<_> = unused.map(|prefix| prefix.join(" / ")).collect();
    assert!(
        unused.is_empty(),
        "listed differences the rig no longer has: {unused:#?}"
    );
}

const CHANGES: [(&str, fn(&str) -> String); 9] = [
    (".agentrig/git.yaml", |module| {
        module.replace("prefix: feature/", "prefix: topic/")
    }),
    (".agentrig/hooks/post-commit", |hook| {
        hook.replacen('\n', "\n# note\n", 1)
    }),
    (".agentrig/hooks/pre-commit", |hook| {
        hook.replacen('\n', " \n", 1)
    }),
    (".agentrig/hooks/reference-transaction", reversed),
    (".agentrig/just/checks.just", |recipes| {
        recipes.replacen("\n    ", "\n  ", 1)
    }),
    (".agentrig/just/lint.just", |recipes| {
        recipes.replacen("\n\n", "\n\n\n", 1)
    }),
    (".claude/settings.json", |settings| {
        settings.replace('\n', "\n  ")
    }),
    (".codex/config.toml", |settings| {
        format!("# note\n{settings}")
    }),
    ("justfile", reversed),
];
const REPLACED: [&str; 6] = [
    ".agentrig/hooks/tool.yaml",
    ".agentrig/tools.yaml",
    ".claude/skills",
    ".codex/settings.local.json",
    ".codex/tool",
    "just",
];

fn reversed(text: &str) -> String {
    text.lines().rev().map(|line| format!("{line}\n")).collect()
}

fn edit(root: &Path, path: &str, change: fn(&str) -> String) {
    let file = root.join(path);
    let before = fs::read_to_string(&file).unwrap();
    let after = change(&before);
    assert_ne!(after, before, "{path} did not change");
    fs::write(file, after).unwrap();
}

fn replace(rig: &Path, init: &Path) {
    write(rig, ".agentrig/hooks/tool.yaml", "a: 1\nb: 2\n");
    write(init, ".agentrig/hooks/tool.yaml", "b: 2\na: 1\n");
    write(rig, ".agentrig/tools.yaml", "{}\n");
    fs::remove_file(init.join(".agentrig/tools.yaml")).unwrap();
    fs::remove_file(init.join(".claude/skills")).unwrap();
    symlink("missing", init.join(".claude/skills")).unwrap();
    write(init, ".codex/settings.local.json", "{}");
    fs::write(rig.join(".codex/tool"), [0xff]).unwrap();
    fs::write(init.join(".codex/tool"), [0xfe]).unwrap();
    symlink("missing", init.join("just")).unwrap();
}

// INVARIANT: I053
#[test]
fn the_comparison_names_each_changed_file_and_passes_an_allowed_change() {
    let ((_rig_temp, rig), (_init_temp, init)) = (consumer(), consumer());
    edit(&init, ".agentrig/git.yaml", |module| {
        format!("# note\n{}", reversed(module))
    });
    edit(&init, ".agentrig/bin/agentrig", |launcher| {
        format!("{launcher}# note\n")
    });
    edit(&rig, ".agentrig/hooks/reference-transaction", |hook| {
        hook.replacen('\n', "\n# DECISION: D015\n", 1)
    });
    write(&init, ".claude/settings.local.json", "{}");
    let allowed = unexplained(&differences(&rig, &init));
    assert_eq!(allowed, Vec::<String>::new());

    for (path, change) in CHANGES {
        edit(&init, path, change);
    }
    replace(&rig, &init);
    let named = unexplained(&differences(&rig, &init));
    let edited = CHANGES.iter().map(|(path, _)| *path);
    for changed in edited.chain(REPLACED) {
        let at = changed.replace('/', " / ");
        let reported = named
            .iter()
            .any(|path| *path == at || path.starts_with(&format!("{at} / ")));
        assert!(reported, "{changed} is missing from {named:#?}");
    }
}
