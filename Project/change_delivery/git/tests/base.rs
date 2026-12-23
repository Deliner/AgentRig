// DECISION: D285
use super::{commit, installed, start, written};
use crate::shared::testing::tests::{configure, git, invoke, run, runtime};
use std::fs;

const MOVING: [&str; 7] = [
    "-C",
    "-fc",
    "--copy --force",
    "-M",
    "-fm",
    "--move --force",
    "--mov -f",
];
const NESTED: &str = "nested:
  purpose: Move the base from a subdirectory
  argv: [git, branch, -f, trunk, HEAD]
  cwd: nested
  access: unconfined
";

#[test]
fn write_commands_refuse_to_copy_or_rename_a_branch_and_keep_both() {
    let (_temp, root) = installed();
    let base = git(&root, &["rev-parse", "trunk"]);
    start(&root, "kept");
    commit(&root, "feature.txt", "feature");
    let tip = git(&root, &["rev-parse", "HEAD"]);
    for options in MOVING {
        let attempt = written(&root, &format!("git branch {options} task/kept trunk"));
        assert_ne!(attempt.code, Some(0), "{options}: {}", attempt.output());
        let explained = attempt.stderr.contains("does not run git branch with");
        assert!(explained, "{options}: {}", attempt.output());
        assert_eq!(git(&root, &["rev-parse", "trunk"]), base, "{options}");
        assert_eq!(git(&root, &["rev-parse", "task/kept"]), tip, "{options}");
    }
    let listed = written(&root, "git branch --merged task/kept");
    assert_eq!(listed.code, Some(0), "{}", listed.output());
}

#[test]
fn a_catalog_command_in_a_subdirectory_cannot_change_the_base() {
    let (_temp, root) = installed();
    let base = git(&root, &["rev-parse", "trunk"]);
    start(&root, "nested");
    commit(&root, "feature.txt", "feature");
    fs::create_dir(root.join("nested")).unwrap();
    configure(&root, "commands", NESTED);
    let attempt = invoke(&root, &["run", "nested"]);
    assert_ne!(attempt.code, Some(0), "{}", attempt.output());
    let named = attempt.stderr.contains("trunk changes only through");
    assert!(named, "{}", attempt.output());
    assert_eq!(git(&root, &["rev-parse", "trunk"]), base);
}

#[test]
fn a_merged_feature_branch_named_in_another_case_is_retained() {
    let (_temp, root) = installed();
    let tip = git(&root, &["rev-parse", "trunk"]);
    let gone = "0".repeat(tip.len());
    let update = format!("{tip} {gone} refs/heads/TASK/merged\n");
    let mut guard = runtime(&root, &["guard-reference", "prepared"]);
    let deleted = run(&mut guard, &update);
    assert_eq!(deleted.code, Some(1), "{}", deleted.output());
    assert!(deleted.stderr.contains("retained"), "{}", deleted.stderr);
}
