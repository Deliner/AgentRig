// DECISION: D261
use super::modes::{approved, excepted, repointed, rule, switched, unhooked};
use super::{STATE, committed, installed, merge, read, start};
use crate::shared::testing::tests::{
    configure, describe_state, edit_yaml, git, git_run, invoke, synchronize, write,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

type Edit = fn(&Path);

const LINT: &str = ".agentrig/lint.yaml";
const RAISED: &str = "rules.file-size.error";
const CHECKS: &str = ".agentrig/checks.yaml";
const GIT: &str = ".agentrig/git.yaml";
const RUST: &str = ".agentrig/rust.yaml";
const CLIPPY: &str = "clippy.toml";
const UNAPPROVED: &str = "has not approved";
const MANIFEST: &str = "rustflags: []\nmanifest: Cargo.toml\n";
const THRESHOLDS: &str = "avoid-breaking-exported-api = false
disallowed-methods = [\"std::env::var\"]
max-struct-bools = 1
trivial-copy-size-limit = 16
";

fn held(name: &str, text: &str) -> (TempDir, PathBuf) {
    let (temp, root) = installed();
    write(&root, name, text);
    git(&root, &["add", "."]);
    unhooked(&root, "held");
    start(&root, "weakening");
    (temp, root)
}

fn replaced(root: &Path, from: &str, to: &str) {
    let settings = read(root, CLIPPY).replace(from, to);
    write(root, CLIPPY, &settings);
}

fn lint_check(root: &Path, edit: fn(&mut Value)) {
    edit_yaml(&root.join(CHECKS), |checks: &mut Value| {
        let mut all = checks.as_array_mut().unwrap().iter_mut();
        edit(all.find(|check| check["id"] == "lint").unwrap());
    });
}

fn refused(root: &Path, name: &str, weakenings: &[Edit]) {
    for mode in ["slave", "master"] {
        switched(root, mode);
        for (index, weaken) in weakenings.iter().enumerate() {
            weaken(root);
            let refused = committed(root, "weakened");
            let output = refused.output();
            assert_eq!(refused.code, Some(1), "{mode} {index}: {output}");
            for named in [name, UNAPPROVED] {
                assert!(refused.stderr.contains(named), "{mode} {index}: {output}");
            }
            git(root, &["reset", "-q", "--hard"]);
        }
    }
}

fn file_size(root: &Path, error: u32) {
    edit_yaml(&root.join(LINT), |lint: &mut Value| {
        rule(lint, "file-size")["error"] = json!(error);
    });
}

#[test]
fn a_weakening_committed_around_the_hook_in_master_is_named_and_not_merged_until_approved() {
    let (_temp, root) = installed();
    start(&root, "around");
    switched(&root, "master");
    file_size(&root, 100_000);
    describe_state(&root, "A test VAC.");
    git(&root, &["add", "."]);
    unhooked(&root, "around");
    let refused = invoke(&root, &["feature-merge"]);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    for named in [LINT, RAISED, UNAPPROVED] {
        assert!(refused.stderr.contains(named), "{}", refused.stderr);
    }
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    assert!(approved.stdout.contains(RAISED), "{}", approved.stdout);
    merge(&root);
}

#[test]
fn a_lint_exception_committed_around_the_hook_is_not_merged_until_approved() {
    let (_temp, root) = installed();
    start(&root, "excepted");
    excepted(&root);
    describe_state(&root, "A test VAC.");
    git(&root, &["add", "."]);
    unhooked(&root, "excepted");
    let refused = invoke(&root, &["feature-merge"]);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    let named = "probe.yaml:1 D001 panic-path above key: value";
    assert!(refused.stderr.contains(named), "{}", refused.stderr);
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    assert!(approved.stdout.contains(named), "{}", approved.stdout);
    merge(&root);
}

fn git_settings_wait(root: &Path) {
    configure(root, "git", "keep: [local/]\n");
    describe_state(root, "A test VAC.");
    git(root, &["add", GIT, STATE]);
    let refused = git_run(root, &["commit", "-qm", "unapproved"]);
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    for named in [GIT, UNAPPROVED] {
        assert!(refused.stderr.contains(named), "{}", refused.stderr);
    }
}

#[test]
fn a_mode_prepared_in_another_runtime_directory_does_not_replace_the_users_mode() {
    let (_temp, root) = installed();
    start(&root, "prepared");
    write(&root, ".cache/other/records/mode", "\"master\"");
    repointed(&root, "runtime", ".cache/other");
    git_settings_wait(&root);
}

#[test]
fn slave_switched_on_after_an_approved_move_of_the_runtime_directory_holds_on_the_branch() {
    let (_temp, root) = installed();
    start(&root, "moved");
    switched(&root, "master");
    repointed(&root, "runtime", ".cache/other");
    synchronize(&root);
    approved(&root);
    switched(&root, "slave");
    git_settings_wait(&root);
}

#[test]
fn a_proposal_reaches_no_records_of_the_committed_runtime_directory_after_an_unstaged_move() {
    let (_temp, root) = installed();
    start(&root, "smuggled");
    let mode = ".cache/runtime/records/mode";
    let proposed = format!(".cache/other/proposal/{mode}");
    write(&root, &proposed, "\"master\"");
    repointed(&root, "runtime", ".cache/other");
    let refused = invoke(&root, &["approve"]);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    let named = format!("{mode} lies in .git, in the runtime directory");
    assert!(refused.stderr.contains(&named), "{}", refused.stderr);
    assert!(!root.join(mode).exists());
}

#[test]
fn an_approved_weakening_that_was_undone_needs_a_new_approval_to_return() {
    let (_temp, root) = installed();
    start(&root, "returning");
    switched(&root, "master");
    file_size(&root, 100_000);
    approved(&root);
    file_size(&root, 450);
    let tightened = committed(&root, "tightened");
    assert_eq!(tightened.code, Some(0), "{}", tightened.output());
    file_size(&root, 100_000);
    let refused = committed(&root, "returned");
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    for named in [RAISED, UNAPPROVED] {
        assert!(refused.stderr.contains(named), "{}", refused.stderr);
    }
}

#[test]
fn in_master_an_unstaged_move_of_the_lint_settings_frees_no_weakening_of_the_committed_ones() {
    let (_temp, root) = installed();
    start(&root, "aside");
    switched(&root, "master");
    fs::copy(root.join(LINT), root.join("other-lint.yaml")).unwrap();
    edit_yaml(
        &root.join(".agentrig/project.yaml"),
        |project: &mut Value| {
            project["paths"]["lint"] = json!("other-lint.yaml");
        },
    );
    configure(
        &root,
        "commands",
        "left:\n  purpose: Show the left settings\n  argv: [cat, .agentrig/lint.yaml]\n",
    );
    file_size(&root, 100_000);
    describe_state(&root, "A test VAC.");
    git(&root, &["add", LINT, STATE]);
    let refused = git_run(&root, &["commit", "-qm", "weakened"]);
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    for named in [LINT, RAISED, UNAPPROVED] {
        assert!(refused.stderr.contains(named), "{}", refused.stderr);
    }
}

#[test]
fn a_new_entry_that_may_select_nothing_waits_for_the_user_once_the_project_has_sources() {
    let (_temp, root) = held("Project/kept.txt", "kept\n");
    let marking: [Edit; 1] = [|root| {
        lint_check(root, |lint| {
            lint["include"] = json!(["**", "nowhere/**"]);
            lint["empty"] = json!(["nowhere/**"]);
        });
    }];
    refused(&root, "lint.empty", &marking);
}

#[test]
fn a_weaker_lint_check_commits_only_with_the_users_approval() {
    let (_temp, root) = held("kept.txt", "kept\n");
    let weakenings: [Edit; 3] = [
        |root| lint_check(root, |lint| lint["include"] = json!(["shared.txt"])),
        |root| lint_check(root, |lint| lint["warning"] = json!(true)),
        |root| {
            edit_yaml(&root.join(CHECKS), |checks: &mut Value| {
                let all = checks.as_array_mut().unwrap();
                all.retain(|check| check["id"] != "lint");
            });
        },
    ];
    refused(&root, CHECKS, &weakenings);
    weakenings[1](&root);
    approved(&root);
}

#[test]
fn turning_clippy_away_from_its_manifest_commits_only_with_the_users_approval() {
    let (_temp, root) = held(RUST, MANIFEST);
    let weakenings: [Edit; 2] = [
        |root| write(root, RUST, &MANIFEST.replace("Cargo", "other/Cargo")),
        |root| write(root, RUST, "rustflags: []\n"),
    ];
    refused(&root, RUST, &weakenings);
    weakenings[1](&root);
    approved(&root);
}

#[test]
fn clippy_settings_tighten_freely_and_weaken_only_with_the_users_approval() {
    let (_temp, root) = held(CLIPPY, THRESHOLDS);
    let weakenings: [Edit; 5] = [
        |root| replaced(root, "max-struct-bools = 1", "max-struct-bools = 3"),
        |root| replaced(root, "size-limit = 16", "size-limit = 8"),
        |root| replaced(root, "\"std::env::var\"", ""),
        |root| replaced(root, "max-struct-bools = 1\n", ""),
        |root| fs::remove_file(root.join(CLIPPY)).unwrap(),
    ];
    refused(&root, CLIPPY, &weakenings);
    replaced(&root, "max-struct-bools = 1", "max-struct-bools = 0");
    replaced(&root, "size-limit = 16", "size-limit = 32");
    let accepted = committed(&root, "tightened");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    replaced(&root, "size-limit = 32", "size-limit = 8");
    approved(&root);
}
