use crate::system_access::atomic_files::Overlay;
use std::fs;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::Path;
use tempfile::TempDir;

fn project() -> (TempDir, Overlay) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    let closed = root.join("runtime");
    fs::create_dir_all(&closed).unwrap();
    let overlay = Overlay {
        mirror: closed.join("proposal"),
        root,
        bases: closed.join("records/proposed"),
        closed: vec![closed],
    };
    (temp, overlay)
}

fn written(path: &Path, content: &str, mode: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn read(overlay: &Overlay, name: &str) -> String {
    fs::read_to_string(overlay.root.join(name)).unwrap()
}

fn proposed(overlay: &Overlay, names: &[&str]) {
    for name in names {
        overlay.propose(Path::new(name), b"proposed").unwrap();
    }
}

fn refusal(overlay: &Overlay) -> String {
    let error = overlay.apply().err().unwrap();
    format!("{error:#}")
}

#[test]
fn an_overlay_restores_replaced_and_created_files_or_commits_by_removing_its_mirror() {
    let (_temp, overlay) = project();
    written(&overlay.root.join("kept"), "before", 0o644);
    proposed(&overlay, &["kept", "new/deep/file", "new/other"]);
    let applied = overlay.apply().unwrap();
    assert_eq!(read(&overlay, "new/deep/file"), "proposed");
    let undone = applied.undone(anyhow::anyhow!("the settings are invalid"));
    let message = format!("{undone:#}");
    for named in ["restored", "the settings are invalid"] {
        assert!(message.contains(named), "{message}");
    }
    assert_eq!(read(&overlay, "kept"), "before");
    assert!(!overlay.root.join("new").exists());
    let names = overlay.apply().unwrap().commit().unwrap();
    assert_eq!(names, ["kept", "new/deep/file", "new/other"]);
    for name in names {
        assert_eq!(read(&overlay, &name), "proposed");
    }
    assert!(!overlay.mirror.exists());
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn inode(path: &Path) -> u64 {
    fs::metadata(path).unwrap().ino()
}

#[test]
fn an_overlay_puts_every_file_as_a_new_file_with_kept_or_proposed_permissions() {
    let (_temp, overlay) = project();
    let (root, mirror) = (&overlay.root, &overlay.mirror);
    let [tool, settings, added] = ["bin/tool", "settings.yaml", "new/run"];
    written(&root.join(tool), "old tool", 0o755);
    written(&root.join(settings), "old settings", 0o644);
    proposed(&overlay, &[tool, settings, added]);
    written(&mirror.join(tool), "new tool", 0o600);
    written(&mirror.join(settings), "new settings", 0o600);
    written(&mirror.join(added), "created", 0o755);
    let kept = [(tool, 0o755), (settings, 0o644)];
    let original = kept.map(|(path, _)| fs::File::open(root.join(path)).unwrap());
    let applied = overlay.apply().unwrap();
    for ((path, permissions), before) in kept.iter().zip(&original) {
        assert_ne!(inode(&root.join(path)), before.metadata().unwrap().ino());
        assert_eq!(mode(&root.join(path)), *permissions, "{path}");
    }
    assert_eq!(read(&overlay, tool), "new tool");
    assert_eq!(mode(&root.join(added)), 0o755);
    let replaced = kept.map(|(path, _)| fs::File::open(root.join(path)).unwrap());
    drop(applied.undone(anyhow::anyhow!("refused")));
    for ((path, permissions), after) in kept.iter().zip(&replaced) {
        assert_ne!(inode(&root.join(path)), after.metadata().unwrap().ino());
        assert_eq!(mode(&root.join(path)), *permissions, "{path}");
    }
    assert_eq!(read(&overlay, tool), "old tool");
    assert_eq!(read(&overlay, settings), "old settings");
    assert!(!root.join(added).exists());
}

#[test]
fn a_file_changed_created_or_deleted_after_its_proposal_refuses_the_whole_overlay() {
    let changes: [(&str, fn(&Path)); 3] = [
        ("settings", |path| fs::write(path, "newer").unwrap()),
        ("settings", |path| fs::remove_file(path).unwrap()),
        ("unwritten", |path| fs::write(path, "newer").unwrap()),
    ];
    for (name, change) in changes {
        let (_temp, overlay) = project();
        written(&overlay.root.join("first"), "before", 0o644);
        written(&overlay.root.join("settings"), "before", 0o644);
        proposed(&overlay, &["first", name]);
        let path = overlay.root.join(name);
        change(&path);
        let left = fs::read(&path).ok();
        let message = refusal(&overlay);
        let explained = format!("{name} changed after its proposal was made");
        assert!(message.contains(&explained), "{message}");
        assert_eq!(fs::read(&path).ok(), left);
        assert_eq!(read(&overlay, "first"), "before");
    }
}

#[test]
fn a_rewritten_proposal_keeps_the_content_it_began_from_until_it_is_deleted() {
    let (_temp, overlay) = project();
    let target = overlay.root.join("settings");
    let proposal = overlay.mirror.join("settings");
    let write = || {
        overlay.track(&proposal).unwrap();
        written(&proposal, "proposed", 0o644);
    };
    written(&target, "before", 0o644);
    written(&proposal, "untracked", 0o644);
    let message = refusal(&overlay);
    assert!(message.contains("no record"), "{message}");
    fs::remove_file(&proposal).unwrap();
    write();
    fs::write(&target, "newer").unwrap();
    write();
    let message = refusal(&overlay);
    assert!(message.contains("changed after"), "{message}");
    assert_eq!(read(&overlay, "settings"), "newer");
    fs::remove_file(&proposal).unwrap();
    write();
    overlay.apply().unwrap().commit().unwrap();
    assert_eq!(read(&overlay, "settings"), "proposed");
}

#[test]
fn a_link_or_a_directory_in_place_of_one_target_changes_nothing() {
    let obstacles: [(&str, fn(&Path)); 2] = [
        ("symbolic link", |path| symlink("first", path).unwrap()),
        ("second", |path| fs::create_dir(path).unwrap()),
    ];
    for (explained, place) in obstacles {
        let (_temp, overlay) = project();
        let second = overlay.root.join("second");
        written(&overlay.root.join("first"), "before", 0o644);
        place(&second);
        let kind = fs::symlink_metadata(&second).unwrap().file_type();
        proposed(&overlay, &["first", "second"]);
        let message = refusal(&overlay);
        assert!(message.contains(explained), "{message}");
        assert_eq!(read(&overlay, "first"), "before");
        assert_eq!(fs::symlink_metadata(&second).unwrap().file_type(), kind);
    }
}

#[test]
fn a_file_that_cannot_be_written_leaves_every_file_as_it_was() {
    let (_temp, overlay) = project();
    let names = ["added/file", "first", "locked/file"];
    written(&overlay.root.join("first"), "before", 0o644);
    written(&overlay.root.join("locked/file"), "before", 0o644);
    proposed(&overlay, &names);
    let locked = overlay.root.join("locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let message = refusal(&overlay);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    for named in ["the previous files are restored", "locked/file"] {
        assert!(message.contains(named), "{message}");
    }
    assert!(!overlay.root.join("added").exists());
    assert_eq!(read(&overlay, "first"), "before");
    assert_eq!(read(&overlay, "locked/file"), "before");
    assert!(names.iter().all(|name| overlay.mirror.join(name).exists()));
}

#[test]
fn a_failed_restore_names_its_file_and_still_restores_the_others() {
    let (_temp, overlay) = project();
    let names = ["first", "second"];
    for name in names {
        written(&overlay.root.join(name), "before", 0o644);
    }
    proposed(&overlay, &names);
    let applied = overlay.apply().unwrap();
    let first = overlay.root.join("first");
    fs::remove_file(&first).unwrap();
    fs::create_dir(&first).unwrap();
    let undone = applied.undone(anyhow::anyhow!("the settings are invalid"));
    let message = format!("{undone:#}");
    for named in ["the settings are invalid", first.to_str().unwrap()] {
        assert!(message.contains(named), "{message}");
    }
    assert_eq!(read(&overlay, "second"), "before");
}

#[test]
fn a_path_into_git_the_closed_directory_or_outside_refuses_the_whole_overlay() {
    let closed = [
        ".git/config",
        ".GIT/hooks/pre-commit",
        "nested/.git/config",
        "runtime/records/mode",
        "alias/records/mode",
        "outside/file",
    ];
    for name in closed {
        let (temp, overlay) = project();
        let first = "-first";
        written(&overlay.root.join(".git/config"), "before", 0o644);
        written(&overlay.root.join(first), "before", 0o644);
        symlink("runtime", overlay.root.join("alias")).unwrap();
        symlink(temp.path(), overlay.root.join("outside")).unwrap();
        proposed(&overlay, &[first, name]);
        let message = refusal(&overlay);
        let explained = "the whole proposal is refused";
        assert!(message.contains(explained), "{name}: {message}");
        assert!(message.contains(name), "{name}: {message}");
        assert_eq!(read(&overlay, first), "before", "{name}");
        assert_eq!(read(&overlay, ".git/config"), "before", "{name}");
        assert!(!overlay.root.join("runtime/records/mode").exists());
        assert!(!temp.path().join("file").exists());
    }
}
