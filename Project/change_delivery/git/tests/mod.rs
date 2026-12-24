mod approval;
mod base;
mod card_numbers;
mod cleanup;
mod compaction;
mod guards;
mod integration;
mod isolation;
mod modes;
mod pin;
mod push;
mod review;
mod state;
mod weakening;

use crate::tests::{
    Run, commit_identity, configure, describe_state, git, git_run, invoke, synchronize, write,
};
use std::{fs, path::Path, path::PathBuf};
use tempfile::TempDir;

const STATE: &str = "Ledger/State.md";
const REVIEWED_CARD: &str = "Ledger/Drafts/RIG-299";
const MARK: &str = "# DECISION: D001\n";

const PROBE_COMMAND: &str = r#"probe:
  purpose: Block delivery on request
  argv: [sh, -c, 'test -z "$BLOCK_DELIVERY"']
"#;
const PROBE_CHECK: &str = "- id: probe
  kind: command
  command: probe
  skill: .agentrig/skills/repair/SKILL.md
";

fn installed() -> (TempDir, PathBuf) {
    installed_for("RIG")
}

fn installed_for(key: &str) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    git(&root, &["init", "-q", "-b", "trunk"]);
    commit_identity(&root);
    fs::write(root.join("shared.txt"), "initial\n").unwrap();
    let args = ["init", "--base", "trunk", "--prefix", "task/", "--key", key];
    let initialized = invoke(&root, &args);
    assert_eq!(initialized.code, Some(0), "{}", initialized.output());
    configure(&root, "commands", PROBE_COMMAND);
    configure(&root, "checks", PROBE_CHECK);
    synchronize(&root);
    write(
        &root,
        &format!("Ledger/Drafts/{key}-300.md"),
        &format!("# {key}-300 — Name the keys\n"),
    );
    git(&root, &["add", "."]);
    let unhooked = ["-c", "core.hooksPath=/dev/null"];
    git(
        &root,
        &[&unhooked[..], &["commit", "-qm", "installed"]].concat(),
    );
    (temp, root)
}

fn start(root: &Path, name: &str) {
    git(root, &["switch", "-qc", &format!("task/{name}")]);
}

fn start_card(root: &Path, name: &str) {
    let started = invoke(root, &["feature-start", name]);
    assert_eq!(started.code, Some(0), "{}", started.output());
}

fn approve_commands(root: &Path, addition: &str) {
    configure(root, "commands", addition);
    synchronize(root);
    let approved = invoke(root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
}

fn answer(root: &Path, text: &str) {
    crate::tests::answer(root, REVIEWED_CARD, text);
}

fn reviewed(root: &Path) {
    crate::tests::reviewed(root, REVIEWED_CARD);
}

fn delivered(root: &Path) -> Run {
    reviewed(root);
    invoke(root, &["feature-merge"])
}

fn merge(root: &Path) {
    let merged = delivered(root);
    assert_eq!(merged.code, Some(0), "{}", merged.output());
}

fn read(root: &Path, name: &str) -> String {
    fs::read_to_string(root.join(name)).unwrap()
}

fn written(root: &Path, words: &str) -> Run {
    let args: Vec<_> = ["run", "write", "--"]
        .into_iter()
        .chain(words.split(' '))
        .collect();
    invoke(root, &args)
}

fn committed(root: &Path, message: &str) -> Run {
    describe_state(root, "A test VAC.");
    git(root, &["add", "."]);
    git_run(root, &["commit", "-qm", message])
}

fn commit(root: &Path, name: &str, text: &str) {
    fs::write(root.join(name), text).unwrap();
    describe_state(root, "A test VAC.");
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", name]);
}
