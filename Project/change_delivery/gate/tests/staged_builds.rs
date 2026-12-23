use super::evidence;
use crate::shared::testing::tests::{REPAIR, Run, git, project, run, runtime, write};
use serde_json::Value;
use std::{
    fs::{self, File},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, SystemTime},
};
use tempfile::TempDir;

const COMMANDS: &str = "edit:
  argv: [sh, -c, 'test ! -e edited.rs || cp edited.rs crate/src/main.rs']
value:
  argv: [cargo, run, --offline, --manifest-path, crate/Cargo.toml]
";
const MANIFEST: &str = "[package]\nname = \"value\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const MAIN: &str = "crate/src/main.rs";
const INCLUDED: &str = "crate/included.txt";
const INCLUDING: &str = "fn main() {
    let expected = include_str!(\"../included.txt\") == \"text\\n\";
    std::process::exit(if expected { 0 } else { 3 });
}
";
const CHANGED: &str = "checked index inputs changed";

fn cargo_project() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let check = |id| format!("- id: {id}\n  kind: command\n  command: {id}\n  skill: {REPAIR}\n");
    project(&root, COMMANDS, &["edit", "value"].map(check).concat());
    write(&root, ".gitignore", "Cargo.lock\n");
    write(&root, "crate/Cargo.toml", MANIFEST);
    write(&root, MAIN, &program(0));
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    (temp, root)
}

fn program(value: i32) -> String {
    format!(
        "fn main() {{
    let manifest = env!(\"CARGO_MANIFEST_DIR\");
    println!(\"manifest {{manifest}}\");
    let present = std::path::Path::new(manifest).join(\"Cargo.toml\").exists();
    std::process::exit(if present {{ {value} }} else {{ 7 }});
}}
"
    )
}

fn stage(root: &Path, path: &str, text: &str) {
    write(root, path, text);
    git(root, &["add", path]);
}

fn stage_link(root: &Path, target: &str) {
    symlink(target, root.join(INCLUDED)).unwrap();
    git(root, &["add", INCLUDED]);
}

fn staged_check(root: &Path, temporary: &Path) -> Run {
    let mut command = runtime(root, &["check", "--staged"]);
    run(command.env("TMPDIR", temporary), "")
}

fn rebuilt(result: &Run, code: i32) {
    assert_eq!(result.code, Some(code), "{}", result.output());
    assert!(
        result.output().contains("Compiling value"),
        "{}",
        result.output()
    );
}

fn reused(result: &Run) {
    assert_eq!(result.code, Some(0), "{}", result.output());
    assert!(
        !result.output().contains("Compiling"),
        "{}",
        result.output()
    );
}

fn refused(result: &Run) {
    assert_eq!(result.code, Some(2), "{}", result.output());
    assert!(result.stderr.contains(CHANGED), "{}", result.stderr);
}

fn other_run(root: &Path) -> File {
    let directory = root.join(".runtime/staged");
    fs::create_dir_all(&directory).unwrap();
    let lock = File::create(directory.join("lock")).unwrap();
    lock.lock().unwrap();
    lock
}

fn exported(temporary: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let mut directories = fs::read_dir(temporary).unwrap();
        let present = directories.any(|entry| entry.unwrap().path().join(MAIN).exists());
        if present {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the run did not export its index");
}

// DECISION: D160
// DECISION: D161
#[test]
fn staged_cargo_check_reuses_unchanged_builds_and_checks_only_staged_code() {
    let (_temp, root) = cargo_project();
    let first = tempfile::tempdir().unwrap();
    rebuilt(&staged_check(&root, first.path()), 0);
    stage(&root, "notes.md", "note\n");
    write(&root, MAIN, &program(3));
    reused(&staged_check(&root, first.path()));
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let file = File::options().write(true).open(root.join(MAIN)).unwrap();
    file.set_modified(old).unwrap();
    git(&root, &["add", MAIN]);
    let changed = staged_check(&root, first.path());
    assert_eq!(changed.code, Some(3), "{}", changed.output());
    first.close().unwrap();
    let second = tempfile::tempdir().unwrap();
    let moved = staged_check(&root, second.path());
    rebuilt(&moved, 3);
    let output = moved.output();
    let (_, printed) = output.split_once("manifest ").unwrap();
    let manifest = Path::new(printed.lines().next().unwrap());
    fs::create_dir(manifest.parent().unwrap()).unwrap();
    rebuilt(&staged_check(&root, second.path()), 3);
}

// DECISION: D283
#[test]
fn a_build_is_reused_until_a_link_leads_to_another_unchanged_file() {
    let (_temp, root) = cargo_project();
    let temporary = tempfile::tempdir().unwrap();
    stage(&root, MAIN, INCLUDING);
    stage(&root, "crate/text.txt", "text\n");
    stage(&root, "crate/other.txt", "other\n");
    stage_link(&root, "text.txt");
    rebuilt(&staged_check(&root, temporary.path()), 0);
    reused(&staged_check(&root, temporary.path()));
    fs::remove_file(root.join(INCLUDED)).unwrap();
    stage_link(&root, "other.txt");
    rebuilt(&staged_check(&root, temporary.path()), 3);
}

// DECISION: D283
#[test]
fn a_build_is_reused_until_staged_attributes_convert_an_unchanged_file() {
    let (_temp, root) = cargo_project();
    let temporary = tempfile::tempdir().unwrap();
    stage(&root, MAIN, INCLUDING);
    stage(&root, INCLUDED, "text\n");
    stage(&root, "crate/.gitattributes", "*.txt text\n");
    rebuilt(&staged_check(&root, temporary.path()), 0);
    reused(&staged_check(&root, temporary.path()));
    stage(&root, "crate/.gitattributes", "*.txt text eol=crlf\n");
    rebuilt(&staged_check(&root, temporary.path()), 3);
}

fn hour_ahead(value: &mut Value) {
    const TIME: &str = "secs_since_epoch";
    for (key, inner) in value.as_object_mut().into_iter().flatten() {
        let time = (key == TIME).then(|| inner.as_u64()).flatten();
        match time {
            Some(seconds) => *inner = Value::from(seconds + 3600),
            None => hour_ahead(inner),
        }
    }
}

fn touch_hour_ahead(directory: &Path) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let nested = path.is_dir();
        if nested {
            touch_hour_ahead(&path);
        } else {
            let file = File::options().append(true).open(&path).unwrap();
            let written = file.metadata().unwrap().modified().unwrap();
            file.set_modified(written + Duration::from_secs(3600))
                .unwrap();
        }
    }
}

// DECISION: D160
#[test]
fn a_change_staged_after_the_clock_was_set_back_is_built() {
    let (_temp, root) = cargo_project();
    let temporary = tempfile::tempdir().unwrap();
    rebuilt(&staged_check(&root, temporary.path()), 0);
    let staged = root.join(".runtime/staged");
    let record = staged.join("stamps.json");
    let mut times: Value = serde_json::from_str(&fs::read_to_string(&record).unwrap()).unwrap();
    hour_ahead(&mut times);
    fs::write(&record, times.to_string()).unwrap();
    touch_hour_ahead(&staged.join("target"));
    stage(&root, MAIN, &program(3));
    rebuilt(&staged_check(&root, temporary.path()), 3);
}

#[test]
fn a_change_staged_while_a_run_waits_is_refused_and_judged_by_the_next_run() {
    let (_temp, root) = cargo_project();
    let temporary = tempfile::tempdir().unwrap();
    let waited = thread::scope(|scope| {
        let other_run = other_run(&root);
        let waiting = scope.spawn(|| staged_check(&root, temporary.path()));
        exported(temporary.path());
        stage(&root, MAIN, &program(3));
        drop(other_run);
        waiting.join().unwrap()
    });
    refused(&waited);
    assert_eq!(evidence(&root)["status"], "inputs-changed");
    rebuilt(&staged_check(&root, temporary.path()), 3);
}

#[test]
fn a_check_that_edits_its_export_is_refused_and_its_builds_are_not_reused() {
    let (_temp, root) = cargo_project();
    let temporary = tempfile::tempdir().unwrap();
    stage(&root, "edited.rs", &program(0));
    stage(&root, MAIN, &program(3));
    refused(&staged_check(&root, temporary.path()));
    git(&root, &["rm", "-q", "--cached", "edited.rs"]);
    rebuilt(&staged_check(&root, temporary.path()), 3);
}
