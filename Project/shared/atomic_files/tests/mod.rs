use super::{Overlay, digest, load_json, save_json};
use std::fs;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::Path;

#[test]
fn fingerprints_are_lowercase_sha256_hex_of_the_content() {
    assert_eq!(
        digest(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn json_serialization_failure_preserves_the_previous_artifact() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("result.json");
    let original = serde_json::json!({"status": "accepted"});
    save_json(&path, &original).unwrap();
    let before = fs::read(&path).unwrap();
    let invalid = std::collections::BTreeMap::from([(vec![1, 2], "not a JSON object key")]);
    assert!(save_json(&path, &invalid).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    let updated = serde_json::json!({"status": "completed"});
    save_json(&path, &updated).unwrap();
    let actual: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(actual, updated);
}

#[test]
fn json_loads_saved_values_and_tells_an_absent_file_from_an_invalid_one() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("result.json");
    let absent: Option<Vec<u8>> = load_json(&path).unwrap();
    assert_eq!(absent, None);
    save_json(&path, &vec![1, 2]).unwrap();
    let loaded: Option<Vec<u8>> = load_json(&path).unwrap();
    assert_eq!(loaded, Some(vec![1, 2]));
    fs::write(&path, b"{").unwrap();
    let invalid = load_json::<Vec<u8>>(&path).unwrap_err();
    assert!(invalid.to_string().contains("result.json"), "{invalid}");
}

#[test]
fn an_overlay_restores_replaced_and_created_files_or_commits_by_removing_its_mirror() {
    let temp = tempfile::tempdir().unwrap();
    let (root, mirror) = (temp.path().join("root"), temp.path().join("mirror"));
    fs::create_dir_all(mirror.join("new")).unwrap();
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("kept"), "before").unwrap();
    fs::write(mirror.join("kept"), "after").unwrap();
    fs::write(mirror.join("new/file"), "created").unwrap();
    let overlay = Overlay {
        mirror: &mirror,
        root: &root,
    };
    overlay.apply().unwrap().restore().unwrap();
    assert_eq!(fs::read_to_string(root.join("kept")).unwrap(), "before");
    assert!(!root.join("new/file").exists());
    overlay.apply().unwrap().commit().unwrap();
    assert_eq!(fs::read_to_string(root.join("kept")).unwrap(), "after");
    assert_eq!(
        fs::read_to_string(root.join("new/file")).unwrap(),
        "created"
    );
    assert!(!mirror.exists());
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn inode(path: &Path) -> u64 {
    fs::metadata(path).unwrap().ino()
}

fn written(path: &Path, content: &str, mode: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn an_overlay_puts_every_file_as_a_new_file_with_kept_or_proposed_permissions() {
    let temp = tempfile::tempdir().unwrap();
    let (root, mirror) = (temp.path().join("root"), temp.path().join("mirror"));
    let [tool, settings, added] = ["bin/tool", "settings.yaml", "new/run"];
    written(&root.join(tool), "old tool", 0o755);
    written(&root.join(settings), "old settings", 0o644);
    written(&mirror.join(tool), "new tool", 0o600);
    written(&mirror.join(settings), "new settings", 0o600);
    written(&mirror.join(added), "created", 0o755);
    let overlay = Overlay {
        mirror: &mirror,
        root: &root,
    };
    let kept = [(tool, 0o755), (settings, 0o644)];
    let original = kept.map(|(path, _)| inode(&root.join(path)));
    let applied = overlay.apply().unwrap();
    let replaced = kept.map(|(path, _)| inode(&root.join(path)));
    for ((path, permissions), (before, after)) in kept.iter().zip(original.iter().zip(&replaced)) {
        assert_ne!(before, after, "{path}");
        assert_eq!(mode(&root.join(path)), *permissions, "{path}");
    }
    assert_eq!(fs::read_to_string(root.join(tool)).unwrap(), "new tool");
    assert_eq!(mode(&root.join(added)), 0o755);
    applied.restore().unwrap();
    for ((path, permissions), after) in kept.iter().zip(&replaced) {
        assert_ne!(inode(&root.join(path)), *after, "{path}");
        assert_eq!(mode(&root.join(path)), *permissions, "{path}");
    }
    assert_eq!(fs::read_to_string(root.join(tool)).unwrap(), "old tool");
    assert_eq!(
        fs::read_to_string(root.join(settings)).unwrap(),
        "old settings"
    );
    assert!(!root.join(added).exists());
}

#[test]
fn json_replacement_preserves_symlink_targets_and_reports_missing_parents() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("original.json");
    let link = root.path().join("result.json");
    fs::write(&source, b"original").unwrap();
    std::os::unix::fs::symlink(&source, &link).unwrap();
    save_json(&link, &serde_json::json!({"new": true})).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_file());
    assert_eq!(fs::read(source).unwrap(), b"original");
    assert!(save_json(&root.path().join("missing/result.json"), &0).is_err());
}
