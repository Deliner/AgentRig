use crate::change_delivery::git::tests::{committed, installed, read, start_card};
use crate::tests::{configure, git, invoke, write};
use std::{fs, os::unix::fs::symlink, path::Path, thread};

fn changed(root: &Path, text: &str) {
    fs::write(root.join("shared.txt"), text).unwrap();
    let kept = committed(root, "RIG-300: Change the shared text");
    assert_eq!(kept.code, Some(0), "{}", kept.output());
}

#[test]
fn feature_start_preserves_the_parent_and_rejects_an_existing_branch() {
    let (_temp, root) = installed();
    let base = git(&root, &["rev-parse", "HEAD"]);
    let started = invoke(&root, &["feature-start", "RIG-300-product"]);
    assert_eq!(started.code, Some(0), "{}", started.output());
    assert_eq!(started.stdout.lines().next(), Some("task/RIG-300-product"));
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), base);
    assert_eq!(
        git(&root, &["branch", "--show-current"]),
        "task/RIG-300-product"
    );
    changed(&root, "changed\n");
    write(&root, "Ledger/Drafts/RIG-301.md", "# RIG-301 — Keys\n");
    let nested = invoke(&root, &["feature-start", "RIG-301-another"]);
    assert_eq!(nested.code, Some(2), "{}", nested.output());
    let named = nested.stderr.contains("start from trunk");
    assert!(named, "{}", nested.stderr);
    git(&root, &["switch", "trunk"]);
    let existing = invoke(&root, &["feature-start", "RIG-300-product"]);
    assert_eq!(existing.code, Some(2), "{}", existing.output());
    let named = existing.stderr.contains("already has the branch");
    assert!(named, "{}", existing.stderr);
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), base);
    assert_eq!(read(&root, "shared.txt"), "initial\n");
}

#[test]
fn feature_start_carries_pending_changes_to_the_new_branch() {
    let (_temp, root) = installed();
    let base = git(&root, &["rev-parse", "HEAD"]);
    fs::write(root.join("shared.txt"), "pending\n").unwrap();
    fs::write(root.join("pending.txt"), "pending\n").unwrap();
    let started = invoke(&root, &["feature-start", "RIG-300-product"]);
    assert_eq!(started.code, Some(0), "{}", started.output());
    assert_eq!(
        git(&root, &["branch", "--show-current"]),
        "task/RIG-300-product"
    );
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), base);
    assert_eq!(read(&root, "shared.txt"), "pending\n");
    assert_eq!(read(&root, "pending.txt"), "pending\n");
}

#[test]
fn feature_start_rejects_a_pending_merge_and_an_invalid_name() {
    let (_temp, root) = installed();
    start_card(&root, "RIG-300-product");
    changed(&root, "feature\n");
    git(&root, &["switch", "trunk"]);
    write(&root, "Ledger/Drafts/RIG-301.md", "# RIG-301 — Keys\n");
    let base = git(&root, &["rev-parse", "HEAD"]);
    git(
        &root,
        &["merge", "--no-ff", "--no-commit", "task/RIG-300-product"],
    );
    let merging = invoke(&root, &["feature-start", "RIG-301-other"]);
    assert_eq!(merging.code, Some(2), "{}", merging.output());
    let named = merging.stderr.contains("pending VCS operation");
    assert!(named, "{}", merging.stderr);
    git(&root, &["merge", "--abort"]);
    let invalid = invoke(&root, &["feature-start", "bad:name"]);
    assert_eq!(invalid.code, Some(2), "{}", invalid.output());
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), base);
    assert_eq!(git(&root, &["branch", "--show-current"]), "trunk");
}

#[test]
fn a_card_branch_opens_a_directory_for_temporary_files_outside_git() {
    let (_temp, root) = installed();
    let started = invoke(&root, &["feature-start", "RIG-300-keys"]);
    assert_eq!(started.code, Some(0), "{}", started.output());
    let named = started.stdout.contains(".tmp/RIG-300");
    assert!(named, "{}", started.stdout);
    assert!(root.join(".tmp/RIG-300").is_dir());
    write(&root, ".tmp/RIG-300/probe.sh", "echo probe\n");
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
}

#[test]
fn a_linked_temporary_directory_is_refused_and_its_target_stays_untouched() {
    let (_temp, root) = installed();
    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), root.join(".tmp")).unwrap();
    let refused = invoke(&root, &["feature-start", "RIG-300-keys"]);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    let named = refused.stderr.contains(".tmp must be a directory");
    assert!(named, "{}", refused.stderr);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn a_branch_starts_only_for_a_card_that_waits_for_delivery() {
    let (_temp, root) = installed();
    for (shelf, number) in [("Backlog", 301), ("Plan", 302), ("Archive", 303)] {
        let card = format!("Ledger/{shelf}/RIG-{number}/RIG-{number}.md");
        write(&root, &card, &format!("# RIG-{number} — Keys\n"));
    }
    let refusals = [
        ("backlog-cleanup", "just ledger new"),
        ("RIG-queue", "just ledger new"),
        ("RIG-900-keys", "there is no card RIG-900"),
        ("RIG-303-more", "RIG-303 is delivered"),
        ("RIG-300_Queue", "such as RIG-207-queue-key"),
        ("RIG-300-queue--key", "such as RIG-207-queue-key"),
        ("RIG-0300-queue", "such as RIG-207-queue-key"),
    ];
    for (name, reason) in refusals {
        let refused = invoke(&root, &["feature-start", name]);
        assert_eq!(refused.code, Some(2), "{name}: {}", refused.output());
        assert!(
            refused.stderr.contains(reason),
            "{name}: {}",
            refused.stderr
        );
        assert_eq!(git(&root, &["branch", "--show-current"]), "trunk");
    }
    for name in ["RIG-300-queue-key", "RIG-301-queue", "RIG-302"] {
        start_card(&root, name);
        assert_eq!(
            git(&root, &["branch", "--show-current"]),
            format!("task/{name}")
        );
        git(&root, &["switch", "-q", "trunk"]);
    }
}

fn refused_for(root: &Path, name: &str, branch: &str) {
    let branches = git(root, &["for-each-ref"]);
    let refused = invoke(root, &["feature-start", name]);
    assert_eq!(refused.code, Some(2), "{name}: {}", refused.output());
    let named = refused
        .stderr
        .contains(&format!("already has the branch {branch};"));
    assert!(named, "{name}: {}", refused.stderr);
    assert_eq!(git(root, &["for-each-ref"]), branches);
    assert_eq!(git(root, &["branch", "--show-current"]), "trunk");
}

#[test]
fn a_card_with_a_branch_gets_no_second_one() {
    let (_temp, root) = installed();
    start_card(&root, "RIG-300-keys");
    git(&root, &["switch", "-q", "trunk"]);
    for name in ["RIG-300-again", "RIG-300-keys", "RIG-300"] {
        refused_for(&root, name, "task/RIG-300-keys");
    }
    write(&root, "Ledger/Drafts/RIG-30.md", "# RIG-30 — Keys\n");
    start_card(&root, "RIG-30-keys");
    git(&root, &["switch", "-q", "trunk"]);
    fs::remove_dir_all(root.join(".tmp")).unwrap();
    fs::write(root.join(".tmp"), "").unwrap();
    refused_for(&root, "RIG-300-again", "task/RIG-300-keys");
}

#[test]
fn branches_started_at_once_for_one_card_leave_it_one() {
    let (_temp, root) = installed();
    let names = ["RIG-300-a", "RIG-300-b", "RIG-300-c", "RIG-300-d"];
    let started = thread::scope(|scope| {
        let running = names.map(|name| {
            let root = &root;
            scope.spawn(move || invoke(root, &["feature-start", name]))
        });
        running.map(|start| start.join().unwrap())
    });
    let succeeded = started.iter().filter(|start| start.code == Some(0));
    assert_eq!(succeeded.count(), 1);
    let refused = started.iter().filter(|start| start.code == Some(2));
    assert_eq!(refused.count(), 3);
    let branches = git(&root, &["for-each-ref", "refs/heads/task"]);
    assert_eq!(branches.lines().count(), 1, "{branches}");
}

#[test]
fn a_branch_whose_name_is_no_text_stops_no_card() {
    let (_temp, root) = installed();
    let head = git(&root, &["rev-parse", "HEAD"]);
    let mut packed = format!("{head} refs/heads/old-").into_bytes();
    packed.extend_from_slice(b"\xff\n");
    fs::write(root.join(".git/packed-refs"), packed).unwrap();
    start_card(&root, "RIG-300-keys");
}

#[test]
fn a_branch_known_only_from_the_configured_remote_belongs_to_its_card() {
    let (_temp, root) = installed();
    let pushed = "refs/remotes/origin/task/RIG-300-keys";
    git(&root, &["update-ref", pushed, "HEAD"]);
    configure(&root, "git", "remote: origin\n");
    refused_for(&root, "RIG-300-again", "task/RIG-300-keys");
    write(&root, ".tmp/RIG-300/probe.sh", "echo probe\n");
    assert_eq!(git(&root, &["status", "--porcelain", "--", ".tmp"]), "");
    git(&root, &["update-ref", "-d", pushed]);
    start_card(&root, "RIG-300-again");
}
