// DECISION: D287
use crate::change_delivery::git::tests::{
    approve_commands, commit, committed, delivered, installed, reviewed, start, start_card,
};
use crate::tests::{Run, commit_identity, configure, git, git_run, invoke, run, runtime, write};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs::{self, Permissions},
    mem::DropGuard,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const IGNORED: &str = "build/\ndata/\n.env*\n";
const WAIT: &str = r#"wait:
  purpose: Wait as a task job
  argv: [sh, -c, 'echo ready; exec sleep 60']
"#;
const OWNER: &str = "other-owner";
const OPERATION: &str = ".cache/runtime/git-operation.json";
const SESSION: &str = ".cache/runtime/records/reminders/neighbour.json";
const STATE: [&str; 7] = [
    OPERATION,
    SESSION,
    ".cache/runtime/staged/lock",
    ".cache/runtime/records/approved",
    ".cache/runtime/records/mode",
    ".cache/runtime/proposal/stable.txt",
    ".cache/runtime/records/compaction",
];

fn succeeded(root: &Path) -> Run {
    let merged = delivered(root);
    assert_eq!(merged.code, Some(0), "{}", merged.output());
    merged
}

fn approve(root: &Path) {
    let approved = invoke(root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
}

fn unhooked(root: &Path, message: &str) {
    git(root, &["add", "."]);
    git(
        root,
        &["-c", "core.hooksPath=/dev/null", "commit", "-qm", message],
    );
}

fn owned(root: &Path, args: &[&str]) -> Value {
    let result = run(runtime(root, args).env("WORKER_OWNER", OWNER), "");
    assert_eq!(result.code, Some(0), "{}", result.output());
    serde_json::from_str(&result.stdout).unwrap()
}

fn running(root: &Path) -> String {
    let started = owned(root, &["job-start", "wait"]);
    let identifier = started["run_id"].as_str().unwrap().to_owned();
    let deadline = Instant::now() + Duration::from_secs(5);
    while owned(root, &["job-status", &identifier])["state"] != "running" {
        assert!(Instant::now() < deadline, "{identifier} did not start");
        std::thread::sleep(Duration::from_millis(10));
    }
    identifier
}

fn listed(root: &Path) -> Vec<String> {
    let rows = owned(root, &["jobs"]);
    let rows = rows.as_array().unwrap();
    rows.iter()
        .map(|row| row["run_id"].as_str().unwrap().to_owned())
        .collect()
}

fn completed(root: &Path) -> String {
    let probed = invoke(root, &["run", "probe"]);
    assert_eq!(probed.code, Some(0), "{}", probed.output());
    listed(root).pop().unwrap()
}

fn built(root: &Path, outside: &Path) {
    fs::write(outside.join("target.txt"), "outside").unwrap();
    fs::write(root.join(".gitignore"), IGNORED).unwrap();
    fs::create_dir(root.join("build")).unwrap();
    fs::write(root.join("build/out.bin"), vec![0_u8; 4096]).unwrap();
    fs::write(root.join("build/kept.txt"), "tracked").unwrap();
    symlink(outside, root.join("build/linked")).unwrap();
    git(root, &["add", "-f", "build/kept.txt"]);
}

fn pending(root: &Path) {
    write(root, ".cache/runtime/records/mode", "\"slave\"");
    write(root, ".cache/runtime/proposal/stable.txt", "proposed");
    write(root, OPERATION, r#"["reset", "--hard"]"#);
    write(root, SESSION, "{}");
}

fn worktree(root: &Path, tree: &str) {
    let unhooked = ["-c", "core.hooksPath=/dev/null"];
    let added = ["worktree", "add", "-q", "--detach", tree];
    git(root, &[&unhooked[..], &added].concat());
}

fn nested(root: &Path, name: &str) -> [String; 2] {
    let tree = format!("build/{name}-tree");
    worktree(root, &tree);
    let repository = format!("build/{name}-repository");
    write(root, &format!("{repository}/shared.txt"), "committed");
    let separate = root.join(&repository);
    git(&separate, &["init", "-q"]);
    commit_identity(&separate);
    git(&separate, &["add", "."]);
    git(&separate, &["commit", "-qm", "own"]);
    [tree, repository]
}

#[test]
fn merge_removes_ignored_files_and_finished_runs_but_keeps_state_tracked_and_outside_files() {
    let (_temp, root) = installed();
    let outside = tempfile::tempdir().unwrap();
    start(&root, "sweep");
    approve_commands(&root, WAIT);
    built(&root, outside.path());
    commit(&root, "work.txt", "feature");
    let finished = completed(&root);
    let live = DropGuard::new(running(&root), |identifier| {
        let mut stop = runtime(&root, &["job-stop", &identifier]);
        run(stop.env("WORKER_OWNER", OWNER), "");
    });
    pending(&root);
    let merged = succeeded(&root);
    let named = [
        "removed ignored files, freeing",
        "build/out.bin (4.0 KiB)",
        "finished runs",
    ];
    for name in named {
        assert!(merged.stdout.contains(name), "{name}: {}", merged.stdout);
    }
    assert!(!root.join("build/out.bin").exists());
    assert!(!root.join("build/linked").exists());
    let tracked = fs::read_to_string(root.join("build/kept.txt")).unwrap();
    assert_eq!(tracked, "tracked");
    let target = fs::read_to_string(outside.path().join("target.txt")).unwrap();
    assert_eq!(target, "outside");
    for state in STATE {
        assert!(root.join(state).exists(), "{state}");
    }
    let remaining = listed(&root);
    assert!(remaining.contains(&*live), "{remaining:?}");
    assert!(!remaining.contains(&finished), "{remaining:?}");
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
}

#[test]
fn nested_worktrees_and_repositories_survive_by_name_and_the_output_beside_them_goes() {
    let (_temp, root) = installed();
    start(&root, "nested");
    fs::write(root.join(".gitignore"), IGNORED).unwrap();
    commit(&root, "work.txt", "feature");
    let clean = nested(&root, "clean");
    let dirty = nested(&root, "dirty");
    for name in &dirty {
        write(&root, &format!("{name}/shared.txt"), "unsaved");
    }
    write(&root, "build/out.bin", "output");
    let merged = succeeded(&root);
    let (_, kept) = merged
        .stdout
        .split_once("kept nested repositories and worktrees:")
        .unwrap();
    for name in clean.iter().chain(&dirty) {
        assert!(kept.contains(&format!("  {name}\n")), "{name}: {kept}");
        assert!(root.join(name).join(".git").exists(), "{name}");
    }
    for name in &clean {
        assert_eq!(git(&root.join(name), &["status", "--porcelain"]), "");
    }
    for name in &dirty {
        let text = fs::read_to_string(root.join(name).join("shared.txt")).unwrap();
        assert_eq!(text, "unsaved", "{name}");
    }
    assert!(!root.join("build/out.bin").exists());
}

#[test]
fn an_ignored_agent_directory_stays_whole_and_the_worktree_in_it_is_named() {
    let (_temp, root) = installed();
    fs::write(root.join(".gitignore"), ".claude/\n").unwrap();
    git(&root, &["rm", "-rq", "--cached", ".claude"]);
    unhooked(&root, "ignore the agent directory");
    let own = ".claude/commands/own.md";
    write(&root, own, "written by the user");
    let tree = ".claude/worktrees/neighbour";
    worktree(&root, tree);
    start(&root, "agent");
    commit(&root, "work.txt", "feature");
    let merged = succeeded(&root);
    for name in [".claude/settings.json", ".claude/skills", own, tree] {
        assert!(root.join(name).exists(), "{name}");
    }
    let named = format!("kept nested repositories and worktrees:\n  {tree}\n");
    assert!(merged.stdout.contains(&named), "{}", merged.stdout);
}

#[test]
fn a_directory_whose_lock_is_held_stays_by_name() {
    let (_temp, root) = installed();
    for name in ["held", "free"] {
        write(&root, &format!(".cache/{name}/build.lock"), "");
        write(&root, &format!(".cache/{name}/partial"), "partial");
    }
    let lock = fs::File::open(root.join(".cache/held/build.lock")).unwrap();
    lock.lock().unwrap();
    start(&root, "locks");
    commit(&root, "work.txt", "feature");
    let merged = succeeded(&root);
    let named = "kept directories whose lock another process holds:\n  .cache/held\n";
    assert!(merged.stdout.contains(named), "{}", merged.stdout);
    assert!(root.join(".cache/held/build.lock").exists());
    assert!(root.join(".cache/held/partial").exists());
    assert!(!root.join(".cache/free").exists());
}

#[test]
fn a_kept_path_survives_until_it_leaves_the_list() {
    let (_temp, root) = installed();
    start(&root, "keep");
    fs::write(root.join(".gitignore"), IGNORED).unwrap();
    configure(&root, "git", "keep: ['.env*', 'data/']\n");
    approve(&root);
    fs::write(root.join(".env"), "TOKEN=local\n").unwrap();
    write(&root, "data/local.db", "rows");
    commit(&root, "work.txt", "feature");
    succeeded(&root);
    assert!(root.join(".env").exists());
    assert!(root.join("data/local.db").exists());
    start(&root, "forget");
    configure(&root, "git", "keep: []\n");
    approve(&root);
    commit(&root, "more.txt", "more");
    let merged = succeeded(&root);
    assert!(!root.join(".env").exists());
    assert!(!root.join("data").exists());
    assert!(merged.stdout.contains("  .env ("), "{}", merged.stdout);
}

#[test]
fn only_the_runtimes_pinned_at_the_base_and_at_unmerged_branches_remain() {
    let (_temp, root) = installed();
    configure(&root, "git", "pin: stable.txt\n");
    configure(&root, "hooks", "protected: [.cache/development]\n");
    let pinned = git(&root, &["rev-parse", "HEAD"]);
    fs::write(root.join("stable.txt"), format!("{pinned}\n")).unwrap();
    unhooked(&root, "pin");
    let waiting = "1".repeat(40);
    start(&root, "waiting");
    fs::write(root.join("stable.txt"), format!("{waiting}\n")).unwrap();
    unhooked(&root, "another pin");
    git(&root, &["switch", "-q", "trunk"]);
    let development = root.join(".cache/development");
    let older = "0".repeat(40);
    for name in [pinned.as_str(), &waiting, &older, "build"] {
        fs::create_dir_all(development.join(name).join("bin")).unwrap();
        fs::write(development.join(name).join("bin/agentrig"), name).unwrap();
    }
    start(&root, "runtime");
    commit(&root, "work.txt", "feature");
    succeeded(&root);
    let remaining: BTreeSet<PathBuf> = fs::read_dir(&development)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let expected = [&pinned, &waiting].map(|name| development.join(name));
    assert_eq!(remaining, BTreeSet::from(expected));
}

#[test]
fn an_unreadable_pin_keeps_every_ignored_file() {
    let (_temp, root) = installed();
    configure(&root, "git", "pin: stable.txt\n");
    unhooked(&root, "pin");
    let ignored = root.join(".cache/generated");
    fs::write(&ignored, "generated").unwrap();
    start(&root, "unpinned");
    commit(&root, "work.txt", "feature");
    let refused = delivered(&root);
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    let kept = refused.stderr.contains("ignored files were kept");
    assert!(kept, "{}", refused.stderr);
    assert!(ignored.exists());
}

#[test]
fn an_undeletable_path_leaves_the_merge_done_and_the_next_merge_removes_it() {
    let (_temp, root) = installed();
    let locked = root.join(".cache/locked");
    fs::create_dir(&locked).unwrap();
    fs::write(locked.join("file"), "generated").unwrap();
    let permissions = |mode| fs::set_permissions(&locked, Permissions::from_mode(mode)).unwrap();
    permissions(0o555);
    start(&root, "locked");
    commit(&root, "work.txt", "feature");
    let failed = delivered(&root);
    permissions(0o755);
    assert_eq!(failed.code, Some(1), "{}", failed.output());
    let named = [
        ".cache/locked/file",
        "Permission denied",
        "the next merge retries",
    ];
    for name in named {
        assert!(failed.stderr.contains(name), "{name}: {}", failed.stderr);
    }
    let merge = ["merge-base", "--is-ancestor", "task/locked", "trunk"];
    let included = git_run(&root, &merge);
    assert_eq!(included.code, Some(0), "{}", included.output());
    start(&root, "retry");
    commit(&root, "more.txt", "more");
    succeeded(&root);
    assert!(!locked.exists());
}

#[test]
fn a_merge_removes_the_temporary_files_of_its_card_and_keeps_those_of_others() {
    let (_temp, root) = installed();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("target.txt"), "outside").unwrap();
    start_card(&root, "RIG-300-keys");
    write(&root, ".tmp/RIG-300/deep/probe.sh", "probe");
    symlink(outside.path(), root.join(".tmp/RIG-300/linked")).unwrap();
    write(&root, ".tmp/RIG-301/probe.sh", "neighbour");
    write(&root, ".tmp/stray.txt", "stray");
    write(&root, "work.txt", "feature");
    let kept = committed(&root, "RIG-300: Name the keys");
    assert_eq!(kept.code, Some(0), "{}", kept.output());
    reviewed(&root);
    let mut blocked = runtime(&root, &["feature-merge"]);
    let refused = run(blocked.env("BLOCK_DELIVERY", "1"), "");
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    assert!(root.join(".tmp/RIG-300/deep/probe.sh").exists());
    let merged = succeeded(&root);
    let listed = merged.stdout.contains(".tmp/RIG-300");
    assert!(!listed, "{}", merged.stdout);
    assert!(!root.join(".tmp/RIG-300").exists());
    assert!(!root.join(".tmp/stray.txt").exists());
    assert!(outside.path().join("target.txt").exists());
    let neighbour = fs::read_to_string(root.join(".tmp/RIG-301/probe.sh")).unwrap();
    assert_eq!(neighbour, "neighbour");
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
}
