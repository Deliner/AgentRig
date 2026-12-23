use crate::shared::testing::tests::{REPAIR, commit_identity, git, invoke, project};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const COPY: &str = "exported";

fn copied_by_its_check() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let outside = temp.path().canonicalize().unwrap();
    let root = outside.join("project");
    let copy = outside.join(COPY);
    let command = format!("copy:\n  argv: [cp, -RPp, ., {}]\n", copy.display());
    let check = format!("- id: copy\n  kind: command\n  command: copy\n  skill: {REPAIR}\n");
    project(&root, &command, &check);
    git(&root, &["init", "-q"]);
    commit_identity(&root);
    (temp, root)
}

fn commit(root: &Path) -> String {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "fixture"]);
    git(root, &["rev-parse", "HEAD"])
}

fn revisions(root: &Path) -> (String, String) {
    fs::write(root.join("old name"), b"before\n").unwrap();
    fs::write(root.join("binary"), [0, 255, 10]).unwrap();
    fs::write(root.join("executable"), b"run\n").unwrap();
    fs::set_permissions(root.join("executable"), fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("old name", root.join("link")).unwrap();
    let base = commit(root);
    fs::rename(root.join("old name"), root.join("new name")).unwrap();
    fs::write(root.join("binary"), [0, 255, 20]).unwrap();
    fs::create_dir_all(root.join(".agents/skills/example")).unwrap();
    fs::write(root.join(".agents/skills/example/SKILL.md"), "instructions").unwrap();
    fs::write(root.join("settings"), "committed").unwrap();
    let candidate = commit(root);
    (base, candidate)
}

fn exported(root: &Path, revision: &str) -> PathBuf {
    let result = invoke(root, &["check", "--revision", revision]);
    assert_eq!(result.code, Some(0), "{}", result.output());
    let outside = root.parent().unwrap();
    let copy = outside.join(revision);
    fs::rename(outside.join(COPY), &copy).unwrap();
    copy
}

#[test]
fn a_revision_check_sees_the_committed_files_and_their_kinds() {
    let (_temp, root) = copied_by_its_check();
    let (base, candidate) = revisions(&root);
    fs::write(root.join("settings"), "uncommitted").unwrap();
    let export = exported(&root, &candidate);
    assert_eq!(fs::read(export.join("settings")).unwrap(), b"committed");
    assert_eq!(
        fs::read(export.join(".agents/skills/example/SKILL.md")).unwrap(),
        b"instructions"
    );
    assert_exported_file_kinds(&export);
    assert!(!export.join("old name").exists());
    assert!(!export.join(".git").exists());
    let previous = exported(&root, &base);
    assert_eq!(fs::read(previous.join("link")).unwrap(), b"before\n");
    assert!(!previous.join("new name").exists());
    assert_eq!(fs::read(root.join("settings")).unwrap(), b"uncommitted");
}

fn assert_exported_file_kinds(root: &Path) {
    assert_eq!(fs::read(root.join("binary")).unwrap(), [0, 255, 20]);
    assert_eq!(
        fs::read_link(root.join("link")).unwrap(),
        Path::new("old name")
    );
    assert_eq!(
        fs::metadata(root.join("executable"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
}

#[test]
fn a_revision_check_rejects_submodules() {
    let (_temp, root) = copied_by_its_check();
    let revision = commit(&root);
    let entry = format!("160000,{revision},dependency");
    git(&root, &["update-index", "--add", "--cacheinfo", &entry]);
    git(&root, &["commit", "-qm", "submodule"]);
    let result = invoke(&root, &["check", "--revision", "HEAD"]);
    assert_eq!(result.code, Some(2), "{}", result.output());
    let named = result
        .stderr
        .contains("cannot include submodule dependency");
    assert!(named, "{}", result.stderr);
}
