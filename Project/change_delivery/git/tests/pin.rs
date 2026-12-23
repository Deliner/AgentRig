// DECISION: D218
use super::modes::rule;
use super::{PROBE_CHECK, commit, committed, installed, read, start};
use crate::shared::testing::tests::{configure, edit_yaml, git, invoke, run, runtime, synchronize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

const PIN: &str = "stable.txt";
const PROPOSED: &str = ".cache/runtime/proposal/stable.txt";
const INSTALLED: &str = ".git/installed";
const INSTALLER: &str = r#"setup:
  purpose: Record the installed revision once the test allows it
  argv: [sh, -c, 'test -f .git/allow && printf "%s\n" "$1" > .git/installed', setup]
  accepts_args: true
"#;

fn head(root: &Path) -> String {
    git(root, &["rev-parse", "HEAD"])
}

fn unhooked(root: &Path, message: &str) {
    git(root, &["add", "."]);
    let unhooked = ["-c", "core.hooksPath=/dev/null"];
    git(root, &[&unhooked[..], &["commit", "-qm", message]].concat());
}

fn pinned(root: &Path, settings: &str) -> String {
    configure(root, "git", settings);
    let first = head(root);
    fs::write(root.join(PIN), format!("{first}\n")).unwrap();
    synchronize(root);
    unhooked(root, "pin");
    first
}

#[test]
fn a_moved_pin_commits_only_when_the_user_approved_a_forward_revision() {
    let (_temp, root) = installed();
    let first = pinned(&root, "pin: stable.txt\n");
    start(&root, "pin");
    commit(&root, "product.txt", "product");
    let product = head(&root);
    let moved = |revision: &str| fs::write(root.join(PIN), format!("{revision}\n")).unwrap();
    moved(&product);
    let unapproved = committed(&root, "unapproved");
    assert_eq!(unapproved.code, Some(1), "{}", unapproved.output());
    assert!(unapproved.stderr.contains(PIN), "{}", unapproved.stderr);
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    let forward = committed(&root, "forward");
    assert_eq!(forward.code, Some(0), "{}", forward.output());
    moved(&first);
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    let backward = committed(&root, "backward");
    assert_eq!(backward.code, Some(1), "{}", backward.output());
    assert!(backward.stderr.contains(PIN), "{}", backward.stderr);
}

#[test]
fn approve_installs_a_proposed_pin_before_writing_it() {
    let (_temp, root) = installed();
    configure(&root, "commands", INSTALLER);
    let first = pinned(&root, "pin: stable.txt\ninstall: setup\n");
    start(&root, "pin");
    fs::create_dir_all(root.join("Project")).unwrap();
    fs::write(root.join("Project/product.txt"), "product").unwrap();
    unhooked(&root, "product");
    let product = head(&root);
    let proposed = invoke(&root, &["propose-pin", "HEAD"]);
    assert_eq!(proposed.code, Some(0), "{}", proposed.output());
    for named in [product.as_str(), "Project/product.txt", "! just approve"] {
        assert!(proposed.stdout.contains(named), "{}", proposed.stdout);
    }
    assert!(!proposed.stdout.contains(PIN), "{}", proposed.stdout);
    assert_eq!(read(&root, PIN).trim(), first);
    let refused = invoke(&root, &["approve"]);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    assert_eq!(read(&root, PIN).trim(), first);
    assert_eq!(read(&root, PROPOSED).trim(), product);
    assert!(!root.join(INSTALLED).exists());
    fs::write(root.join(".git/allow"), "").unwrap();
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    assert_eq!(read(&root, INSTALLED).trim(), product);
    assert_eq!(read(&root, PIN).trim(), product);
    assert!(!root.join(PROPOSED).exists());
    unhooked(&root, "pinned");
    let backward = invoke(&root, &["propose-pin", &first]);
    assert_ne!(backward.code, Some(0), "{}", backward.output());
    assert!(
        backward.stderr.contains("does not descend"),
        "{}",
        backward.stderr
    );
}

struct Mastered {
    _temp: tempfile::TempDir,
    root: PathBuf,
    first: String,
}

fn mastered_product(settings: &str) -> Mastered {
    let (temp, root) = installed();
    fs::write(root.join(".agentrig/checks.yaml"), PROBE_CHECK).unwrap();
    configure(&root, "commands", INSTALLER);
    let first = pinned(&root, settings);
    start(&root, "master");
    fs::create_dir_all(root.join("Project")).unwrap();
    fs::write(root.join("Project/product.txt"), "product").unwrap();
    unhooked(&root, "product");
    let switched = invoke(&root, &["master"]);
    assert_eq!(switched.code, Some(0), "{}", switched.output());
    assert!(
        switched.stdout.contains("mode master"),
        "{}",
        switched.stdout
    );
    Mastered {
        _temp: temp,
        root,
        first,
    }
}

// DECISION: D246
#[test]
fn in_master_propose_pin_installs_and_pins_a_gated_head_that_commits_without_approval() {
    let Mastered { _temp, root, .. } = mastered_product("pin: stable.txt\ninstall: setup\n");
    let product = head(&root);
    fs::write(root.join(".git/allow"), "").unwrap();
    let pinned = invoke(&root, &["propose-pin", "HEAD"]);
    assert_eq!(pinned.code, Some(0), "{}", pinned.output());
    for named in [product.as_str(), "Project/product.txt"] {
        assert!(pinned.stdout.contains(named), "{}", pinned.stdout);
    }
    assert_eq!(read(&root, INSTALLED).trim(), product);
    assert_eq!(read(&root, PIN).trim(), product);
    assert!(!root.join(PROPOSED).exists());
    let accepted = committed(&root, "pinned");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
}

// DECISION: D246
#[test]
fn in_master_propose_pin_refuses_another_revision_a_dirty_tree_and_a_failed_gate() {
    let Mastered { _temp, root, first } = mastered_product("pin: stable.txt\n");
    let earlier = invoke(&root, &["propose-pin", &first]);
    assert_ne!(earlier.code, Some(0), "{}", earlier.output());
    assert!(earlier.stderr.contains("only HEAD"), "{}", earlier.stderr);
    fs::write(root.join("Project/product.txt"), "uncommitted").unwrap();
    let dirty = invoke(&root, &["propose-pin", "HEAD"]);
    assert_ne!(dirty.code, Some(0), "{}", dirty.output());
    assert!(
        dirty.stderr.contains("working tree must be clean"),
        "{}",
        dirty.stderr
    );
    git(&root, &["checkout", "--", "Project/product.txt"]);
    let blocked = run(
        runtime(&root, &["propose-pin", "HEAD"]).env("BLOCK_DELIVERY", "1"),
        "",
    );
    assert_eq!(blocked.code, Some(1), "{}", blocked.output());
    assert!(
        blocked.stderr.contains("ERROR [probe]"),
        "{}",
        blocked.stderr
    );
    assert_eq!(read(&root, PIN).trim(), first);
}

// DECISION: D261
#[test]
fn propose_pin_names_the_settings_a_waiting_proposal_weakens() {
    let (_temp, root) = installed();
    pinned(&root, "pin: stable.txt\n");
    start(&root, "pin");
    let lint = root.join(".cache/runtime/proposal/.agentrig/lint.yaml");
    fs::create_dir_all(lint.parent().unwrap()).unwrap();
    fs::copy(root.join(".agentrig/lint.yaml"), &lint).unwrap();
    edit_yaml(&lint, |lint: &mut Value| {
        rule(lint, "file-size")["error"] = json!(100_000);
    });
    let proposed = invoke(&root, &["propose-pin", "HEAD"]);
    assert_eq!(proposed.code, Some(0), "{}", proposed.output());
    let named = ".agentrig/lint.yaml: rules.file-size.error";
    assert!(proposed.stdout.contains(named), "{}", proposed.stdout);
}

// DECISION: D246
#[test]
fn in_slave_propose_pin_prepares_a_proposal_for_the_users_approval() {
    let Mastered { _temp, root, first } = mastered_product("pin: stable.txt\n");
    let switched = invoke(&root, &["slave"]);
    assert_eq!(switched.code, Some(0), "{}", switched.output());
    assert!(
        switched.stdout.contains("mode slave"),
        "{}",
        switched.stdout
    );
    let proposed = invoke(&root, &["propose-pin", "HEAD"]);
    assert_eq!(proposed.code, Some(0), "{}", proposed.output());
    let asked = proposed.stdout.contains("! just approve");
    assert!(asked, "{}", proposed.stdout);
    assert_eq!(read(&root, PIN).trim(), first);
}
