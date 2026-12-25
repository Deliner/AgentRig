mod affected_checks;
mod outcomes;
mod revision;
mod revision_export;
mod staged;
mod staged_builds;
mod test_inputs;
mod test_map;

use crate::tests::{FAIL, GATE, Run, commit_identity, configure, git, invoke, project, reviewed};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

fn evidence(root: &Path) -> Value {
    let record = fs::read_to_string(root.join(".runtime/checks.json")).unwrap();
    serde_json::from_str(&record).unwrap()
}

fn gated() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, FAIL, GATE);
    (temp, root)
}

fn on_a_feature_branch(commands: &str, checks: &str) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, commands, checks);
    // DECISION: D287
    configure(&root, "git", "keep: [.runtime/checks.json]\n");
    fs::write(root.join(".gitignore"), ".runtime/\n").unwrap();
    fs::create_dir(root.join("notes")).unwrap();
    git(&root, &["init", "-q", "-b", "task/selection"]);
    commit_identity(&root);
    let reset = invoke(&root, &["state-reset"]);
    assert_eq!(reset.code, Some(0), "{}", reset.output());
    (temp, root)
}

fn staged(root: &Path) -> Run {
    invoke(root, &["check", "--staged"])
}

fn merge(root: &Path) -> Run {
    git(root, &["branch", "trunk"]);
    git(root, &["commit", "-qm", "feature"]);
    reviewed(root, "notes/Drafts/RIG-1");
    invoke(root, &["feature-merge"])
}

fn large(root: &Path, lines: usize) {
    fs::write(root.join("src/large.py"), "line\n".repeat(lines)).unwrap();
}

fn stage_an_oversized_source(root: &Path) {
    git(root, &["init", "-q"]);
    large(root, 61);
    git(root, &["add", "."]);
    large(root, 1);
}
