// DECISION: D003
// DECISION: D011
// DECISION: D014
use super::{DECISION, STATE, commit, committed, installed, read, start};
use crate::project_memory::state_template;
use crate::shared::testing::tests::{
    Run, configure, describe_state, git, git_run, hermetic, invoke, run, runtime,
};
use std::{fs, path::Path};

const PRIOR_DECISION: &str = "# D001\n\n## Context\n\nText.\n\n## Chosen\n\nText.\n\n## Rejected\n\nText.\n\n## Rationale\n\nText.\n\n## Consequences\n\nText.\n";

// DECISION: D236
#[test]
fn after_init_the_commit_gate_takes_a_new_decision_only_in_three_sections() {
    let (_temp, root) = installed();
    start(&root, "decision");
    let row = "| [D001](Decisions/001.md) | Choice | [settings](../.agentrig/git.yaml) |\n";
    let index = read(&root, "Ledger/Decisions.md") + row;
    fs::write(root.join("Ledger/Decisions.md"), index).unwrap();
    fs::create_dir_all(root.join("Ledger/Decisions")).unwrap();
    fs::write(root.join("Ledger/Decisions/001.md"), PRIOR_DECISION).unwrap();
    let refused = committed(&root, "prior sections");
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    let sections = ["Decision", "Reasons", "Alternatives"];
    let named = format!("Decisions/001.md: sections must be {sections:?}");
    assert!(refused.output().contains(&named), "{}", refused.output());
    fs::write(root.join("Ledger/Decisions/001.md"), DECISION).unwrap();
    let accepted = committed(&root, "three sections");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
}

// DECISION: D280
#[test]
fn a_changed_file_of_a_project_hook_is_not_committed_without_the_user() {
    let (_temp, root) = installed();
    start(&root, "hooked");
    fs::write(root.join("check.sh"), "exit 0\n").unwrap();
    let hooks = read(&root, ".agentrig/hooks.yaml")
        + "project:\n- name: check\n  event: PreToolUse\n  argv: [sh, check.sh]\n";
    fs::write(root.join(".agentrig/hooks.yaml"), hooks).unwrap();
    git(&root, &["add", "check.sh", ".agentrig/hooks.yaml"]);
    git(
        &root,
        &["commit", "-qm", "declared by the user", "--no-verify"],
    );
    fs::write(root.join("check.sh"), "exit 1\n").unwrap();
    for mode in ["slave", "master"] {
        assert_eq!(invoke(&root, &[mode]).code, Some(0));
        let refused = committed(&root, "weakened check");
        assert_ne!(refused.code, Some(0), "{mode}: {}", refused.output());
        let output = refused.output();
        assert!(output.contains("check.sh"), "{mode}: {output}");
        assert!(output.contains("has not approved"), "{mode}: {output}");
    }
}

// DECISION: D204
const FROM_FEATURE: [&str; 4] = [
    "branch -f trunk HEAD",
    "checkout -B trunk",
    "switch -C trunk",
    "branch -D trunk",
];
const FROM_BASE: [&str; 2] = ["rebase task/moved", "cherry-pick task/moved"];

// INVARIANT: I006
#[test]
fn staged_commit_preserves_unstaged_work() {
    let (_temp, root) = installed();
    start(&root, "atomic");
    let before = git(&root, &["rev-parse", "HEAD"]);
    fs::write(root.join("product.txt"), "staged").unwrap();
    describe_state(&root, "A test VAC.");
    git(&root, &["add", "product.txt", STATE]);
    fs::write(root.join("product.txt"), "later unstaged work").unwrap();
    fs::write(root.join("unrelated.txt"), "user work").unwrap();
    let mut blocked = hermetic("git");
    blocked
        .args(["commit", "-qm", "blocked"])
        .current_dir(&root)
        .env("BLOCK_DELIVERY", "1");
    let blocked = run(&mut blocked, "");
    assert_ne!(blocked.code, Some(0), "{}", blocked.output());
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), before);
    git(&root, &["commit", "-qm", "verified index"]);
    assert_eq!(git(&root, &["show", "HEAD:product.txt"]), "staged");
    assert_eq!(read(&root, "product.txt"), "later unstaged work");
    let committed = git(&root, &["ls-tree", "--name-only", "HEAD"]);
    assert!(!committed.lines().any(|name| name == "unrelated.txt"));
    assert_eq!(read(&root, "unrelated.txt"), "user work");
}

// DECISION: D191
#[test]
fn git_hooks_guard_operations_started_in_a_subdirectory() {
    let (_temp, root) = installed();
    start(&root, "nested");
    let nested = root.join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("product.txt"), "product").unwrap();
    describe_state(&root, "A test VAC.");
    git(&nested, &["add", "-A", ".."]);
    let mut blocked = hermetic("git");
    blocked
        .args(["commit", "-qm", "blocked"])
        .current_dir(&nested)
        .env("BLOCK_DELIVERY", "1");
    let blocked = run(&mut blocked, "");
    assert_ne!(blocked.code, Some(0), "{}", blocked.output());
    git(&nested, &["commit", "-qm", "nested"]);
    assert_eq!(read(&root, STATE), state_template());
    git(&nested, &["branch", "task/merged", "trunk"]);
    let deleted = git_run(&nested, &["branch", "-D", "task/merged"]);
    assert_ne!(deleted.code, Some(0), "{}", deleted.output());
    assert!(deleted.stderr.contains("retained"), "{}", deleted.stderr);
}

// DECISION: D191
#[test]
fn feature_commits_carry_a_described_state() {
    let (_temp, root) = installed();
    start(&root, "described");
    fs::write(root.join("product.txt"), "product").unwrap();
    git(&root, &["add", "product.txt"]);
    let empty = git_run(&root, &["commit", "-qm", "empty State"]);
    assert_eq!(empty.code, Some(1), "{}", empty.output());
    let skill = root.join(".agentrig/skills/edit-state/SKILL.md");
    let named = empty.stderr.contains(skill.to_str().unwrap());
    assert!(named, "{}", empty.stderr);
    describe_state(&root, "A test VAC.");
    git(&root, &["add", STATE]);
    git(&root, &["commit", "-qm", "described"]);
    fs::write(root.join(STATE), state_template()).unwrap();
    git(&root, &["add", STATE]);
    git(&root, &["commit", "-qm", "reset only"]);
    fs::write(root.join("later.txt"), "later").unwrap();
    git(&root, &["add", "later.txt"]);
    git(&root, &["rm", "-q", "--cached", STATE]);
    let removed = git_run(&root, &["commit", "-qm", "removed State"]);
    assert_eq!(removed.code, Some(1), "{}", removed.output());
    let failed = removed.stderr.contains("git failed") && removed.stderr.contains(STATE);
    assert!(failed, "{}", removed.stderr);
}

// INVARIANT: I021
#[test]
fn reference_guard_rejects_deletion_when_the_tip_cannot_be_resolved() {
    let (_temp, root) = installed();
    git(
        &root,
        &["-c", "core.hooksPath=/dev/null", "branch", "task/merged"],
    );
    let unknown = "0".repeat(40);
    let delete = |branch: &str| {
        let update = format!("{unknown} {unknown} refs/heads/task/{branch}\n");
        run(
            &mut runtime(&root, &["guard-reference", "prepared"]),
            &update,
        )
    };
    let merged = delete("merged");
    assert_eq!(merged.code, Some(1), "{}", merged.output());
    assert!(merged.stderr.contains("retained"), "{}", merged.stderr);
    let missing = delete("missing");
    assert_eq!(missing.code, Some(2), "{}", missing.output());
    assert!(!missing.stderr.contains("retained"), "{}", missing.stderr);
}

fn refused(root: &Path, words: &str, base: &str) {
    let args: Vec<_> = ["run", "write", "--", "git"]
        .into_iter()
        .chain(words.split(' '))
        .collect();
    let attempt = invoke(root, &args);
    assert_ne!(attempt.code, Some(0), "{words}: {}", attempt.output());
    let named = attempt.stderr.contains("trunk changes only through");
    assert!(named, "{words}: {}", attempt.output());
    assert_eq!(git(root, &["rev-parse", "trunk"]), base, "{words}");
}

const UNLISTED: [&str; 14] = [
    "push --force",
    "push --delete origin task/gone",
    "push -f",
    "push -fu origin task/git",
    "push --force-with-lease",
    "push --force-if-includes",
    "push origin +trunk",
    "push origin :task/gone",
    "reset --hard",
    "filter-branch",
    "update-ref -d refs/heads/trunk",
    "config --get user.name",
    "-C . reset --hard",
    "-c core.hooksPath=/dev/null commit -qm x",
];
const DENIED: [&str; 4] = [
    "commit --no-verify -qm x",
    "commit -n -qm x",
    "commit --no-verif -qm x",
    "rebase --exec=true trunk",
];

fn written(root: &Path, words: &str) -> Run {
    let args: Vec<_> = ["run", "write", "--"]
        .into_iter()
        .chain(words.split(' '))
        .collect();
    invoke(root, &args)
}

// DECISION: D204
#[test]
fn write_commands_refuse_the_git_operations_that_break_the_rig() {
    let (_temp, root) = installed();
    start(&root, "git");
    commit(&root, "feature.txt", "feature");
    let tip = git(&root, &["rev-parse", "HEAD"]);
    let refusals = [
        (&UNLISTED[..], "runs git only with"),
        (&DENIED[..], "does not run git with"),
    ];
    for (operations, refusal) in refusals {
        for words in operations {
            let attempt = written(&root, &format!("git {words}"));
            assert_ne!(attempt.code, Some(0), "{words}: {}", attempt.output());
            assert!(
                attempt.stderr.contains(refusal),
                "{words}: {}",
                attempt.output()
            );
        }
    }
    fs::write(root.join("feature.txt"), "kept").unwrap();
    let indirect = written(&root, "env git reset --hard HEAD~1");
    assert_ne!(indirect.code, Some(0), "{}", indirect.output());
    assert_eq!(read(&root, "feature.txt"), "kept");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), tip);
    describe_state(&root, "A test VAC.");
    for words in ["git add feature.txt Ledger/State.md", "git commit -qm kept"] {
        let accepted = written(&root, words);
        assert_eq!(accepted.code, Some(0), "{words}: {}", accepted.output());
    }
    assert_eq!(git(&root, &["show", "HEAD:feature.txt"]), "kept");
}

const OPERATION: &str = ".cache/runtime/git-operation.json";
const RESET: &str = r#"["reset", "--hard", "HEAD~1"]"#;

fn two_commits(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let (temp, root) = installed();
    start(&root, name);
    commit(&root, "first.txt", "first");
    commit(&root, "second.txt", "second");
    (temp, root)
}

fn proposed(root: &Path, content: &str) {
    fs::create_dir_all(root.join(OPERATION).parent().unwrap()).unwrap();
    fs::write(root.join(OPERATION), content).unwrap();
}

// DECISION: D266
#[test]
fn a_refused_git_operation_runs_once_when_the_user_approves_it_in_either_mode() {
    let (_temp, root) = two_commits("operation");
    for mode in ["slave", "master"] {
        assert_eq!(invoke(&root, &[mode]).code, Some(0));
        let tip = git(&root, &["rev-parse", "HEAD"]);
        let parent = git(&root, &["rev-parse", "HEAD~1"]);
        let refused = written(&root, "git reset --hard HEAD~1");
        for named in [OPERATION, "`! just approve`"] {
            assert!(refused.stderr.contains(named), "{}", refused.output());
        }
        assert_eq!(git(&root, &["rev-parse", "HEAD"]), tip);
        proposed(&root, RESET);
        let approved = invoke(&root, &["approve"]);
        assert_eq!(approved.code, Some(0), "{}", approved.output());
        let shown = r#"git ["reset","--hard","HEAD~1"]"#;
        assert!(approved.stdout.contains(shown), "{}", approved.stdout);
        assert_eq!(git(&root, &["rev-parse", "HEAD"]), parent);
        let again = invoke(&root, &["approve"]);
        assert_eq!(again.code, Some(0), "{}", again.output());
        assert_eq!(git(&root, &["rev-parse", "HEAD"]), parent);
        git(&root, &["reset", "-q", "--hard", &tip]);
    }
}

// DECISION: D266
#[test]
fn an_unreadable_git_operation_or_one_beside_proposed_files_runs_nothing() {
    let (_temp, root) = two_commits("refusal");
    let tip = git(&root, &["rev-parse", "HEAD"]);
    for content in ["", "[]", "reset --hard HEAD~1", r#"{"args": ["reset"]}"#] {
        proposed(&root, content);
        let refused = invoke(&root, &["approve"]);
        assert_ne!(refused.code, Some(0), "{content}: {}", refused.output());
        let explained = refused.stderr.contains("nothing ran");
        assert!(explained, "{content}: {}", refused.stderr);
    }
    proposed(&root, RESET);
    let file = root.join(".cache/runtime/proposal/note.txt");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "note").unwrap();
    let both = invoke(&root, &["approve"]);
    assert_ne!(both.code, Some(0), "{}", both.output());
    assert!(both.stderr.contains("nothing ran"), "{}", both.stderr);
    assert!(!root.join("note.txt").exists());
    assert!(root.join(OPERATION).exists());
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), tip);
}

// DECISION: D267
#[test]
fn a_waiting_git_operation_runs_neither_beside_another_approval_nor_from_a_catalog_command() {
    let (_temp, root) = two_commits("waiting");
    let tip = git(&root, &["rev-parse", "HEAD"]);
    let approving =
        "approving:\n  purpose: Approve\n  argv: [.agentrig/bin/agentrig, approve, --root, .]\n";
    configure(&root, "commands", approving);
    proposed(&root, RESET);
    let requested = invoke(&root, &["run", "approving"]);
    assert_ne!(requested.code, Some(0), "{}", requested.output());
    let refusal = "does not run inside a catalog command";
    let named = requested.output().contains(refusal);
    assert!(named, "{}", requested.output());
    let beside = invoke(&root, &["approve"]);
    assert_ne!(beside.code, Some(0), "{}", beside.output());
    assert!(beside.stderr.contains("nothing ran"), "{}", beside.stderr);
    assert!(root.join(OPERATION).exists());
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), tip);
    assert!(read(&root, ".agentrig/commands.yaml").contains("approving"));
}

// DECISION: D204
#[test]
fn write_commands_cannot_change_the_base() {
    let (_temp, root) = installed();
    let base = git(&root, &["rev-parse", "trunk"]);
    start(&root, "moved");
    commit(&root, "feature.txt", "feature");
    for words in FROM_FEATURE {
        refused(&root, words, &base);
    }
    for words in FROM_BASE {
        git(&root, &["switch", "-qf", "trunk"]);
        refused(&root, words, &base);
        let (operation, _) = words.split_once(' ').unwrap();
        git_run(&root, &[operation, "--abort"]);
    }
    git(&root, &["switch", "-qf", "trunk"]);
    fs::write(root.join(".git/MERGE_HEAD"), "").unwrap();
    fs::write(root.join("merged.txt"), "merged").unwrap();
    git(&root, &["add", "merged.txt"]);
    refused(&root, "commit -qm merged", &base);
}
