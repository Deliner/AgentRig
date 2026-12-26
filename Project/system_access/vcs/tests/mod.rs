mod context;
mod fixture;
use super::{FileKind, Repository, Revisions};
use fixture::{command, commit, initialize, revisions};
use std::{
    ffi::OsStr,
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

#[test]
fn revisions_are_read_exactly_and_preserve_worktrees() {
    {
        let root = tempfile::tempdir().unwrap();
        let (base, candidate) = revisions(root.path());
        let repository = Repository::new(root.path());
        let (renamed, binary) = (Path::new("new name"), Path::new("binary"));
        let range = Revisions {
            from: &base,
            to: &candidate,
        };
        assert_eq!(repository.read(&candidate, renamed).unwrap(), b"before\n");
        assert_eq!(repository.read(&base, binary).unwrap(), [0, 255, 10]);
        assert_eq!(repository.read(&candidate, binary).unwrap(), [0, 255, 20]);
        assert_eq!(
            repository.changed_paths(range).unwrap(),
            ["binary", "new name", "old name"]
        );
        let tree = repository.tree(&candidate).unwrap();
        assert_eq!(tree["executable"].kind, FileKind::Executable);
        assert_eq!(tree["link"].kind, FileKind::Symlink);
        assert_eq!(tree["new name"].kind, FileKind::File);
        assert!(!tree["binary"].object.is_empty());
        assert_eq!(
            fs::read(root.path().join("new name")).unwrap(),
            b"uncommitted\n"
        );
        assert!(repository.resolve("missing-reference").is_err());
    }
}

#[test]
fn a_name_outside_utf8_is_judged_by_the_ignore_files() {
    let root = tempfile::tempdir().unwrap();
    initialize(root.path());
    fs::write(root.path().join(".gitignore"), "venv/\n").unwrap();
    let names = [&b"venv/na\xefve.txt"[..], b"na\xefve.txt"];
    let [hidden, shown] = names.map(|name| PathBuf::from(OsStr::from_bytes(name)));
    let repository = Repository::new(root.path());
    let unignored = repository
        .ignore_rules()
        .unignored(vec![hidden, shown.clone()]);
    assert_eq!(unignored.unwrap(), [shown]);
}

#[test]
fn a_moved_submodule_is_a_change_even_when_the_project_tells_git_to_ignore_it() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let modules = "[submodule \"library\"]\n\tpath = library\n\turl = ./library\n\tignore = all\n";
    initialize(root);
    fs::write(root.join(".gitmodules"), modules).unwrap();
    let first = commit(root);
    let repository = Repository::new(root);
    let link = |revision: &str| {
        let entry = format!("160000,{revision},library");
        command(
            root,
            "git",
            &["update-index", "--add", "--cacheinfo", &entry],
        );
        let staged = repository.staged_changes().unwrap();
        command(root, "git", &["commit", "-qm", "library"]);
        assert_eq!(staged, ["library"]);
        repository.resolve("HEAD").unwrap()
    };
    let base = link(&first);
    let moved = link(&base);
    let range = Revisions {
        from: &base,
        to: &moved,
    };
    assert_eq!(repository.changed_paths(range).unwrap(), ["library"]);
}

#[test]
fn heads_distinguish_unborn_repositories_from_committed_revisions() {
    {
        let root = tempfile::tempdir().unwrap();
        initialize(root.path());
        let repository = Repository::new(root.path());
        assert_eq!(repository.head().unwrap(), None);
        fs::write(root.path().join("value"), "committed").unwrap();
        let revision = commit(root.path());
        assert_eq!(repository.head().unwrap(), Some(revision));
    }
}

#[test]
fn revision_parents_include_both_merge_sides_and_omit_null_roots() {
    {
        let root = tempfile::tempdir().unwrap();
        initialize(root.path());
        fs::write(root.path().join("base"), "base").unwrap();
        let base = commit(root.path());
        fs::write(root.path().join("left"), "left").unwrap();
        let left = commit(root.path());
        command(root.path(), "git", &["checkout", "-q", &base]);
        fs::write(root.path().join("right"), "right").unwrap();
        let right = commit(root.path());
        command(root.path(), "git", &["merge", "--no-commit", &left]);
        let merged = commit(root.path());
        let repository = Repository::new(root.path());
        assert!(repository.parents(&base).unwrap().is_empty());
        assert_eq!(repository.parents(&left).unwrap(), [base]);
        assert_eq!(repository.parents(&merged).unwrap(), [right, left]);
    }
}
