// DECISION: D268
use crate::shared::testing::tests::{Run, configure, initialized, invoke, run, runtime};
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

fn declare(root: &Path, name: &str, settings: Value) {
    let command = json!({ name: settings });
    configure(root, "commands", &command.to_string());
}

fn listing(script: &str, writes: &[&str]) -> Value {
    json!({"purpose": "p", "argv": ["sh", "-c", script], "writes": writes})
}

fn executed(root: &Path, name: &str, settings: Value) -> Run {
    declare(root, name, settings);
    invoke(root, &["run", name])
}

fn source(root: &Path) -> PathBuf {
    let source = root.join("src/x.rs");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, "kept").unwrap();
    source
}

#[test]
fn a_listed_command_writes_only_its_list_and_its_temporary_directory() {
    let (_temp, root) = initialized();
    let source = source(&root);
    let building = "echo made > build/app && echo made > \"$TMPDIR/scratch\"";
    let built = executed(&root, "building", listing(building, &["build"]));
    assert_eq!(built.code, Some(0), "{}", built.output());
    assert!(root.join("build/app").exists());
    for (name, script) in [
        ("changing", "echo forged > src/x.rs"),
        ("beside", "touch made"),
    ] {
        let refused = executed(&root, name, listing(script, &["build"]));
        assert_ne!(refused.code, Some(0), "{}", refused.output());
        let allowed = "write only its temporary directory and: build (writes of command ";
        assert!(refused.stderr.contains(allowed), "{}", refused.stderr);
    }
    assert_eq!(fs::read_to_string(source).unwrap(), "kept");
    assert!(!root.join("made").exists());
    let testing = executed(
        &root,
        "testing",
        listing("echo x > build/other", &["tmp/test"]),
    );
    assert_ne!(testing.code, Some(0), "{}", testing.output());
    assert!(root.join("tmp/test").is_dir());
    assert!(!root.join("build/other").exists());
}

#[test]
fn a_listed_command_writes_a_listed_cache_outside_the_project() {
    let (_temp, root) = initialized();
    let outside = tempfile::tempdir().unwrap();
    let outside = outside.path().canonicalize().unwrap();
    let cache = outside.join("cache");
    let listed = cache.to_str().unwrap();
    let script = format!("echo made > '{listed}/entry'");
    let cached = executed(&root, "caching", listing(&script, &[listed]));
    assert_eq!(cached.code, Some(0), "{}", cached.output());
    assert!(cache.join("entry").exists());
    let beside = format!("echo made > '{}'", outside.join("entry").display());
    let refused = executed(&root, "escaping", listing(&beside, &[listed]));
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    assert!(!outside.join("entry").exists());
    declare(
        &root,
        "homely",
        listing("echo made > \"$HOME/cache/entry\"", &["~/cache"]),
    );
    let home = run(runtime(&root, &["run", "homely"]).env("HOME", &outside), "");
    assert_eq!(home.code, Some(0), "{}", home.output());
}

#[test]
fn a_list_leaves_the_network_to_the_access_of_the_command() {
    let (_temp, root) = initialized();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let script = format!("exec 3<>/dev/tcp/127.0.0.1/{port}");
    let settings = json!({"purpose": "p", "argv": ["bash", "-c", script], "writes": ["build"]});
    let connected = executed(&root, "connecting", settings);
    assert_eq!(connected.code, Some(0), "{}", connected.output());
}

#[test]
fn a_background_job_keeps_to_the_list() {
    let (_temp, root) = initialized();
    let source = source(&root);
    declare(
        &root,
        "later",
        listing("echo forged > src/x.rs", &["build"]),
    );
    let started = invoke(&root, &["job-start", "later"]);
    assert_eq!(started.code, Some(0), "{}", started.output());
    let started: Value = serde_json::from_str(&started.stdout).unwrap();
    let identifier = started["run_id"].as_str().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let finished = loop {
        let status = invoke(&root, &["job-status", identifier]);
        let status: Value = serde_json::from_str(&status.stdout).unwrap();
        let ended = !status["exit_code"].is_null();
        if ended {
            break status;
        }
        assert!(Instant::now() < deadline, "{status}");
        thread::sleep(Duration::from_millis(10));
    };
    assert_ne!(finished["exit_code"], 0, "{finished}");
    assert_eq!(fs::read_to_string(source).unwrap(), "kept");
}

#[test]
fn configuration_refuses_a_list_that_could_not_be_enforced() {
    let unenforceable = [
        json!({"purpose": "p", "argv": ["true"], "writes": ["build"], "access": "read-only"}),
        json!({"purpose": "p", "argv": ["true"], "writes": ["build"], "own_sandboxes": true}),
        json!({"purpose": "p", "argv": ["true"], "writes": ["build"],
               "programs": {"true": {"access": "unconfined"}}}),
        json!({"purpose": "p", "argv": ["true"], "writes": ["../outside"]}),
    ];
    for settings in unenforceable {
        let (_temp, root) = initialized();
        let checked = executed(&root, "listed", settings.clone());
        assert_ne!(checked.code, Some(0), "{settings}: {}", checked.output());
        let named = checked.output().contains("commands.listed.writes");
        assert!(named, "{settings}: {}", checked.output());
    }
}
