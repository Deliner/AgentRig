use crate::project_setup::init;
use crate::tests::{invoke, repository};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

mod clippy;
mod clone;
mod coverage;
mod defaults;
mod delivery;
mod doctor;
mod joined_packages;
mod recipes;
mod runtime;
mod rustflags;
mod test_forms;
mod tested_targets;
mod toolchain;
mod visibility;

const GENERATED: [&str; 3] = ["target", "__pycache__", ".pytest_cache"];

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let generated = GENERATED.iter().any(|ignored| name == *ignored);
        let directory = entry.path().is_dir();
        if generated {
            continue;
        } else if directory {
            copy(&entry.path(), &to.join(&name));
        } else {
            fs::copy(entry.path(), to.join(&name)).unwrap();
        }
    }
}

fn example(language: &str, root: &Path) {
    let examples = repository().join("Project/tests/examples");
    copy(
        &examples.join(language).join("Project"),
        &root.join("Project"),
    );
}

fn installed_runtime(root: &Path) -> PathBuf {
    let mut runtimes = fs::read_dir(root.join(".agentrig/bin"))
        .unwrap()
        .map(|entry| entry.unwrap().path().join("agentrig"))
        .filter(|path| path.is_file());
    let runtime = runtimes.next().unwrap();
    assert_eq!(runtimes.next(), None);
    runtime
}

fn initialized(language: &str) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let linted_crate = language == "rust";
    if linted_crate {
        example(language, &root);
    }
    let args = ["--key", "RIG", "--language", language].map(str::to_owned);
    assert_eq!(init(&root, &args).unwrap(), 0);
    (temp, root)
}

fn lint(root: &Path) -> (Option<i32>, Vec<Value>) {
    let result = invoke(root, &["lint", "--json"]);
    let found = serde_json::from_str(&result.stdout);
    let found = found.unwrap_or_else(|error| panic!("{error}: {}", result.output()));
    (result.code, found)
}

fn text<'a>(item: &'a Value, field: &str) -> &'a str {
    item[field].as_str().unwrap()
}
