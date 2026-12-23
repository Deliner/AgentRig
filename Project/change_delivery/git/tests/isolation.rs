use super::{installed, start};
use crate::shared::testing::tests::{configure, describe_state, git, synchronize};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const FIXTURE: &str = r#"set -eu
directory=$(mktemp -d)
trap 'rm -rf "$directory"' EXIT
cd "$directory"
git init -q
git config user.name fixture
git config user.email fixture@example.invalid
echo fixture > fixture.txt
git add fixture.txt
git -c core.hooksPath=/dev/null commit -qm fixture
"#;
const CHECK: &str = "- id: fixture
  kind: command
  command: fixture
  skill: .agentrig/skills/repair/SKILL.md
";

fn checked_by_a_command_with_its_own_repository() -> (TempDir, PathBuf) {
    let (temp, root) = installed();
    let argv = json!(["sh", "-c", FIXTURE]);
    let command = format!(
        "fixture:\n  purpose: Commit in its own repository\n  argv: {argv}\n  access: unconfined\n"
    );
    configure(&root, "commands", &command);
    configure(&root, "checks", CHECK);
    synchronize(&root);
    git(&root, &["add", "."]);
    let unhooked = "-c core.hooksPath=/dev/null commit -qm checked";
    git(&root, &unhooked.split(' ').collect::<Vec<_>>());
    (temp, root)
}

fn holds_only_the_commit_of(root: &Path, product: &str) {
    assert_eq!(git(root, &["log", "--format=%s", "trunk.."]), "product");
    let files = git(root, &["show", "--name-only", "--format=", "HEAD"]);
    assert_eq!(files, format!("Ledger/State.md\n{product}"));
    let tracked = git(root, &["ls-files", "fixture.txt"]);
    assert_eq!(tracked, "");
    assert_eq!(git(root, &["config", "user.name"]), "Test");
}

#[test]
fn a_commit_in_a_linked_worktree_keeps_the_repository_from_its_checks() {
    let (_temp, root) = checked_by_a_command_with_its_own_repository();
    let other = tempfile::tempdir().unwrap();
    let linked = other.path().canonicalize().unwrap().join("linked");
    let path = linked.to_str().unwrap();
    git(&root, &["worktree", "add", "-q", "-b", "task/linked", path]);
    fs::write(linked.join("product.txt"), "product").unwrap();
    describe_state(&linked, "A test VAC.");
    git(&linked, &["add", "."]);
    git(&linked, &["commit", "-qm", "product"]);
    holds_only_the_commit_of(&linked, "product.txt");
}

#[test]
fn a_commit_of_all_changes_keeps_its_index_from_its_checks() {
    let (_temp, root) = checked_by_a_command_with_its_own_repository();
    start(&root, "all");
    fs::write(root.join("shared.txt"), "changed\n").unwrap();
    describe_state(&root, "A test VAC.");
    git(&root, &["commit", "-qam", "product"]);
    holds_only_the_commit_of(&root, "shared.txt");
}
