use crate::tests::{commit_identity, git, invoke, reviewed, write};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const BRANCH: &str = "feature/APP-1-keys";
const CARD: &str = "Ledger/Drafts/APP-1.md";
const TRIAL: &str = ".tmp/APP-1/trial.txt";

fn done(root: &Path, args: &[&str]) {
    let result = invoke(root, args);
    assert_eq!(result.code, Some(0), "{args:?}: {}", result.output());
}

fn commit(root: &Path, message: &str) {
    git(root, &["add", "."]);
    let unhooked = ["-c", "core.hooksPath=/dev/null", "commit", "-qm", message];
    git(root, &unhooked);
}

fn published() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    git(&base, &["init", "-q", "--bare", "-b", "main", "remote"]);
    git(&base, &["init", "-q", "-b", "main", "source"]);
    let source = base.join("source");
    commit_identity(&source);
    git(&source, &["remote", "add", "origin", "../remote"]);
    done(&source, &["init", "--key", "APP"]);
    write(&source, CARD, "# APP-1 — Name the keys\n");
    commit(&source, "Install the rig");
    git(&source, &["push", "-q", "origin", "main"]);
    done(&source, &["feature-start", "APP-1-keys"]);
    write(&source, "keys.txt", "keys\n");
    commit(&source, "APP-1: Name the keys");
    git(&source, &["push", "-q", "origin", BRANCH]);
    git(&base, &["clone", "-q", "remote", "clone"]);
    let clone = base.join("clone");
    commit_identity(&clone);
    (temp, clone)
}

// INVARIANT: I049
#[test]
fn a_clone_hides_the_temporary_files_of_a_card_from_git() {
    let (_temp, clone) = published();
    assert_eq!(
        git(&clone, &["branch", "--format=%(refname:short)"]),
        "main"
    );
    git(&clone, &["switch", "-q", BRANCH]);
    write(&clone, TRIAL, "trial\n");
    let status = ["status", "--porcelain", "--untracked-files=all"];
    assert_eq!(git(&clone, &status), "");
    git(&clone, &["add", "."]);
    assert_eq!(git(&clone, &["ls-files", ".tmp"]), "");

    fs::remove_file(clone.join(CARD)).unwrap();
    reviewed(&clone, "Ledger/Drafts/APP-1");
    assert!(clone.join(TRIAL).exists());
    let merge = invoke(&clone, &["feature-merge"]).output();
    assert!(!merge.contains(".tmp/"), "{merge}");
    write(&clone, ".git/info/exclude", ".cache/\n");
    done(&clone, &["feature-merge"]);
    assert_eq!(git(&clone, &["branch", "--show-current"]), "main");
    assert_eq!(git(&clone, &["show", "main:keys.txt"]), "keys");
}
