use crate::change_delivery::git::tests::{
    commit, committed, installed, installed_for, merge, start_card,
};
use crate::tests::{git, git_run, write};
use std::{fs, path::Path};

fn refused(root: &Path, message: &str, reasons: &[&str]) {
    let head = git(root, &["rev-parse", "HEAD"]);
    write(root, "product.txt", message);
    let attempt = committed(root, message);
    assert_ne!(attempt.code, Some(0), "{message}: {}", attempt.output());
    for reason in reasons {
        assert!(
            attempt.stderr.contains(reason),
            "{message}: {}",
            attempt.stderr
        );
    }
    assert_eq!(git(root, &["rev-parse", "HEAD"]), head, "{message}");
}

fn accepted(root: &Path, message: &str) {
    write(root, "product.txt", message);
    let attempt = committed(root, message);
    assert_eq!(attempt.code, Some(0), "{message}: {}", attempt.output());
}

#[test]
fn a_commit_on_a_card_branch_starts_with_the_number_of_that_card() {
    let (_temp, root) = installed_for("APP");
    start_card(&root, "APP-300-login");
    let form = "`APP-300: what it changes`";
    for message in [
        "Add the login",
        "APP-301: Add the login",
        "APP-3000: Add the login",
        "APP-300:",
        "APP-300 Add the login",
    ] {
        refused(&root, message, &[form]);
    }
    accepted(&root, "APP-300: Add the login after APP-301");
    let reworded = git_run(
        &root,
        &["commit", "-q", "--amend", "--no-verify", "-m", "Login"],
    );
    assert_ne!(reworded.code, Some(0), "{}", reworded.output());
    assert!(reworded.stderr.contains(form), "{}", reworded.stderr);
}

#[test]
fn the_first_line_of_a_message_holds_a_hundred_characters() {
    let (_temp, root) = installed();
    start_card(&root, "RIG-300-keys");
    let longest = format!("RIG-300: {}", "ж".repeat(91));
    refused(&root, &format!("{longest}ж"), &["101", "100"]);
    accepted(&root, &format!("{longest}\n\n{}", "ж".repeat(200)));
}

#[test]
fn a_commit_names_every_decision_and_invariant_it_cancels() {
    let (_temp, root) = installed();
    let records = [
        "Ledger/Decisions/105.md",
        "Ledger/Decisions/106.md",
        "Ledger/Invariants/007.md",
    ];
    for record in records {
        write(&root, record, "Text.\n");
    }
    git(&root, &["add", "."]);
    let unhooked = ["-c", "core.hooksPath=/dev/null", "commit", "-qm", "records"];
    git(&root, &unhooked);
    start_card(&root, "RIG-300-keys");
    for record in records {
        fs::remove_file(root.join(record)).unwrap();
    }
    git(&root, &["add", "."]);
    let attempt = |message: &str| git_run(&root, &["commit", "-q", "--no-verify", "-m", message]);
    let silent = attempt("RIG-300: Cancel D105 and D1060");
    assert_ne!(silent.code, Some(0), "{}", silent.output());
    assert!(
        silent.stderr.contains("cancels D106, I007;"),
        "{}",
        silent.stderr
    );
    let named = attempt("RIG-300: Cancel D105\n\nD106 and I007 went with it.");
    assert_eq!(named.code, Some(0), "{}", named.output());
}

#[test]
fn commits_of_the_rig_and_those_made_before_keep_their_messages() {
    let (_temp, root) = installed();
    git(&root, &["switch", "-qc", "task/unnumbered"]);
    commit(&root, "earlier.txt", "earlier");
    git(&root, &["branch", "task/RIG-300-keys"]);
    git(&root, &["switch", "-q", "task/RIG-300-keys"]);
    git(&root, &["restore", "--staged", "--worktree", "."]);
    git(&root, &["reset", "-q", "--hard", "HEAD"]);
    accepted(&root, "RIG-300: Name the keys");
    merge(&root);
    let history = git(
        &root,
        &["log", "-4", "--first-parent", "--format=%s", "HEAD^2"],
    );
    let expected =
        "Reset State before integration\nKeep the review\nRIG-300: Name the keys\nearlier.txt";
    assert_eq!(history, expected);
    assert_eq!(
        git(&root, &["log", "-1", "--format=%s"]),
        "Merge branch 'task/RIG-300-keys'"
    );
}
