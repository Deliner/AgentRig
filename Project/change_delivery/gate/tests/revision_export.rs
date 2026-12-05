use crate::change_delivery::gate::revision_export::export_revision;
use crate::shared::testing::tests::{commit_identity, git};
use crate::shared::vcs::Repository;
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

fn commit(root: &Path) -> String {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "fixture"]);
    git(root, &["rev-parse", "HEAD"])
}

fn revisions(root: &Path) -> (String, String) {
    git(root, &["init", "-q"]);
    commit_identity(root);
    fs::write(root.join("old name"), b"before\n").unwrap();
    fs::write(root.join("binary"), [0, 255, 10]).unwrap();
    fs::write(root.join("executable"), b"run\n").unwrap();
    fs::set_permissions(root.join("executable"), fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("old name", root.join("link")).unwrap();
    let base = commit(root);
    fs::rename(root.join("old name"), root.join("new name")).unwrap();
    fs::write(root.join("binary"), [0, 255, 20]).unwrap();
    let candidate = commit(root);
    (base, candidate)
}

#[test]
fn full_revision_exports_preserve_project_inputs_and_file_kinds() {
    let root = tempfile::tempdir().unwrap();
    let (base, _) = revisions(root.path());
    fs::create_dir_all(root.path().join(".agents/skills/example")).unwrap();
    fs::write(
        root.path().join(".agents/skills/example/SKILL.md"),
        "instructions",
    )
    .unwrap();
    fs::write(root.path().join("agentrig.yaml"), "version: 1\n").unwrap();
    let candidate = commit(root.path());
    fs::write(root.path().join("agentrig.yaml"), "dirty").unwrap();
    let repository = Repository::new(root.path());
    let export = export_revision(&repository, &candidate).unwrap();
    assert_eq!(
        fs::read(export.path().join("agentrig.yaml")).unwrap(),
        b"version: 1\n"
    );
    assert_eq!(
        fs::read(export.path().join(".agents/skills/example/SKILL.md")).unwrap(),
        b"instructions"
    );
    assert_exported_file_kinds(export.path());
    assert!(!export.path().join("old name").exists());
    assert!(!export.path().join(".git").exists());
    let previous = export_revision(&repository, &base).unwrap();
    assert_eq!(fs::read(previous.path().join("link")).unwrap(), b"before\n");
    assert!(!previous.path().join("new name").exists());
    assert_eq!(
        fs::read(root.path().join("agentrig.yaml")).unwrap(),
        b"dirty"
    );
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
fn full_revision_export_rejects_submodules() {
    let root = tempfile::tempdir().unwrap();
    let (_, revision) = revisions(root.path());
    let entry = format!("160000,{revision},dependency");
    git(
        root.path(),
        &["update-index", "--add", "--cacheinfo", &entry],
    );
    git(root.path(), &["commit", "-qm", "submodule"]);
    let repository = Repository::new(root.path());
    let error = export_revision(&repository, "HEAD").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("cannot include submodule dependency")
    );
}
