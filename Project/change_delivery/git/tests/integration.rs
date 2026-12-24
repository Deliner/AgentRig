use super::{
    MARK, STATE, approve_commands, commit, delivered, installed, merge, read, reviewed, start,
};
use crate::tests::{RECORD, configure, decide, describe_state, git, git_run, invoke, run, runtime};
use std::{fs, path::Path};

const MUTATING_COMMAND: &str = r#"probe:
  purpose: Mutate a gate input on request
  argv: [sh, -c, 'test -z "$MUTATE_MERGE" || echo changed > product.txt']
"#;

fn diverged(root: &Path) -> String {
    start(root, "product");
    commit(root, "product.txt", "product");
    git(root, &["switch", "-c", "task/product-side"]);
    commit(root, "side.txt", "side");
    git(root, &["restore", "--staged", "--worktree", STATE]);
    git(root, &["switch", "task/product"]);
    commit(root, "main.txt", "main");
    git(root, &["restore", "--staged", "--worktree", STATE]);
    git(
        root,
        &["merge", "--no-ff", "--no-edit", "task/product-side"],
    );
    git(root, &["switch", "trunk"]);
    start(root, "concurrent");
    commit(root, "concurrent.txt", "concurrent");
    merge(root);
    git(root, &["rev-parse", "trunk"])
}

// INVARIANT: I010
#[test]
fn divergent_rebase_preserves_merge_history() {
    let (_temp, root) = installed();
    let initial = git(&root, &["rev-parse", "HEAD"]);
    let direct = git_run(
        &root,
        &["commit", "--allow-empty", "-qm", "direct base commit"],
    );
    assert_ne!(direct.code, Some(0), "{}", direct.output());
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), initial);
    let base = diverged(&root);
    git(&root, &["switch", "task/product"]);
    merge(&root);
    assert_eq!(git(&root, &["branch", "--show-current"]), "trunk");
    let tip = git(&root, &["rev-parse", "task/product"]);
    let rebased = format!("{base}..{tip}");
    let merges = git(&root, &["rev-list", "--count", "--merges", &rebased]);
    assert_eq!(merges, "1");
    let integrated = git(&root, &["rev-list", "--parents", "-1", "trunk"]);
    let parents: Vec<_> = integrated.split_whitespace().skip(1).collect();
    assert_eq!(parents, [base.as_str(), tip.as_str()]);
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
    for name in ["product", "side", "main", "concurrent"] {
        assert_eq!(read(&root, &format!("{name}.txt")), name);
    }
    let deleted = git_run(&root, &["branch", "-D", "task/product"]);
    assert_ne!(deleted.code, Some(0), "{}", deleted.output());
    assert_eq!(git(&root, &["rev-parse", "task/product"]), tip);
}

#[test]
fn conflicting_rebase_can_be_aborted_without_losing_the_feature() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "shared.txt", "product\n");
    reviewed(&root);
    let product = git(&root, &["rev-parse", "HEAD"]);
    git(&root, &["switch", "trunk"]);
    start(&root, "concurrent");
    commit(&root, "shared.txt", "concurrent\n");
    merge(&root);
    let base = git(&root, &["rev-parse", "trunk"]);
    git(&root, &["switch", "task/product"]);
    let conflicted = invoke(&root, &["feature-merge"]);
    assert_ne!(conflicted.code, Some(0), "{}", conflicted.output());
    assert!(
        conflicted.output().contains("CONFLICT"),
        "{}",
        conflicted.output()
    );
    assert_eq!(git(&root, &["rev-parse", "trunk"]), base);
    assert_ne!(git(&root, &["ls-files", "--unmerged"]), "");
    git(&root, &["rebase", "--abort"]);
    assert_eq!(git(&root, &["rev-parse", "HEAD^"]), product);
    assert_eq!(read(&root, "shared.txt"), "product\n");
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
}

#[test]
fn gate_failure_and_dirty_workspace_preserve_branches() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    reviewed(&root);
    let feature = git(&root, &["rev-parse", "HEAD"]);
    let base = git(&root, &["rev-parse", "trunk"]);
    let blocked = run(
        runtime(&root, &["feature-merge"]).env("BLOCK_DELIVERY", "1"),
        "",
    );
    assert_eq!(blocked.code, Some(1), "{}", blocked.output());
    assert!(
        blocked.stderr.contains("ERROR [probe]"),
        "{}",
        blocked.stderr
    );
    assert!(
        blocked.stderr.contains("repair/SKILL.md"),
        "{}",
        blocked.stderr
    );
    assert_eq!(git(&root, &["branch", "--show-current"]), "task/product");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), feature);
    assert_eq!(git(&root, &["rev-parse", "trunk"]), base);
    fs::write(root.join("product.txt"), "uncommitted").unwrap();
    let dirty = invoke(&root, &["feature-merge"]);
    assert_eq!(dirty.code, Some(2), "{}", dirty.output());
    assert!(
        dirty.stderr.contains("working tree must be clean"),
        "{}",
        dirty.stderr
    );
    assert_eq!(read(&root, "product.txt"), "uncommitted");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), feature);
}

#[test]
fn integration_rejects_mutated_gate_inputs() {
    let (_temp, root) = installed();
    start(&root, "mutating-check");
    approve_commands(&root, MUTATING_COMMAND);
    commit(&root, "product.txt", "verified");
    git(&root, &["commit", "-qm", "reset State"]);
    reviewed(&root);
    let feature = git(&root, &["rev-parse", "HEAD"]);
    let base = git(&root, &["rev-parse", "trunk"]);
    let mutated = run(
        runtime(&root, &["feature-merge"]).env("MUTATE_MERGE", "1"),
        "",
    );
    assert_eq!(mutated.code, Some(2), "{}", mutated.output());
    assert!(
        mutated.stderr.contains("checked merge inputs changed"),
        "{}",
        mutated.stderr
    );
    assert_eq!(
        git(&root, &["branch", "--show-current"]),
        "task/mutating-check"
    );
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), feature);
    assert_eq!(git(&root, &["rev-parse", "trunk"]), base);
    assert_eq!(read(&root, "product.txt"), "changed\n");
}

fn restored(root: &Path, hook: &str, generated: &str) {
    fs::write(root.join(hook), generated).unwrap();
    let approved = invoke(root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    commit(root, hook, generated);
}

#[test]
fn refused_switch_to_base_keeps_the_feature_tree() {
    let (_temp, root) = installed();
    let hook = ".agentrig/hooks/reference-transaction";
    let generated = read(&root, hook);
    fs::write(root.join(hook), "#!/bin/sh\nexit 1\n").unwrap();
    let unhooked = ["-c", "core.hooksPath=/dev/null"];
    let refusing = ["commit", "-qam", "base hook refuses every reference update"];
    git(&root, &[&unhooked[..], &refusing].concat());
    git(
        &root,
        &[&unhooked[..], &["switch", "-c", "task/product"]].concat(),
    );
    restored(&root, hook, &generated);
    reviewed(&root);
    let feature = git(&root, &["rev-parse", "HEAD"]);
    let refused = invoke(&root, &["feature-merge"]);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    assert!(
        refused.stderr.contains("aborted by hook"),
        "{}",
        refused.stderr
    );
    assert_eq!(git(&root, &["branch", "--show-current"]), "task/product");
    assert_eq!(git(&root, &["rev-parse", "HEAD^"]), feature);
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
    assert_eq!(read(&root, hook), generated);
}

#[test]
fn a_switch_refused_for_a_local_edit_keeps_the_edit_and_the_base() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "shared.txt", "product\n");
    let base = git(&root, &["rev-parse", "trunk"]);
    git(&root, &["update-index", "--assume-unchanged", "shared.txt"]);
    fs::write(root.join("shared.txt"), "local edit\n").unwrap();
    let refused = delivered(&root);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    let named = refused.stderr.contains("shared.txt");
    assert!(named, "{}", refused.stderr);
    assert_eq!(read(&root, "shared.txt"), "local edit\n");
    assert_eq!(git(&root, &["branch", "--show-current"]), "task/product");
    assert_eq!(git(&root, &["rev-parse", "trunk"]), base);
}

fn keep_untracked_key(root: &Path) {
    fs::write(root.join("local/.gitignore"), "key\n").unwrap();
    git(root, &["rm", "-q", "--cached", "local/key"]);
    configure(root, "git", "keep: [local/]\n");
    let approved = invoke(root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    commit(root, "work.txt", "work");
    fs::write(root.join("local/key"), "own\n").unwrap();
}

#[test]
fn a_kept_file_that_the_branch_stopped_tracking_is_not_overwritten() {
    let (_temp, root) = installed();
    fs::create_dir(root.join("local")).unwrap();
    fs::write(root.join("local/key"), "tracked\n").unwrap();
    git(&root, &["add", "local/key"]);
    let unhooked = ["-c", "core.hooksPath=/dev/null"];
    git(
        &root,
        &[&unhooked[..], &["commit", "-qm", "tracked"]].concat(),
    );
    start(&root, "untrack");
    keep_untracked_key(&root);
    reviewed(&root);
    let feature = git(&root, &["rev-parse", "HEAD"]);
    let refused = invoke(&root, &["feature-merge"]);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    let named = refused
        .stderr
        .contains("tracks: local/key; move them aside");
    assert!(named, "{}", refused.stderr);
    assert_eq!(read(&root, "local/key"), "own\n");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), feature);
    fs::remove_file(root.join("local/key")).unwrap();
    merge(&root);
    assert_eq!(git(&root, &["ls-files", "local/key"]), "");
}

#[test]
fn a_kept_file_that_only_the_branch_tracked_survives_a_merge_without_a_rebase() {
    let (_temp, root) = installed();
    start(&root, "untrack");
    fs::create_dir(root.join("local")).unwrap();
    commit(&root, "local/key", "tracked\n");
    keep_untracked_key(&root);
    merge(&root);
    assert_eq!(read(&root, "local/key"), "own\n");
}

#[test]
fn tags_named_like_the_branches_do_not_replace_them() {
    let (_temp, root) = installed();
    let initial = git(&root, &["rev-parse", "trunk"]);
    start(&root, "product");
    commit(&root, "product.txt", "product");
    git(&root, &["switch", "trunk"]);
    start(&root, "concurrent");
    commit(&root, "concurrent.txt", "concurrent");
    merge(&root);
    let base = git(&root, &["rev-parse", "trunk"]);
    git(&root, &["switch", "task/product"]);
    git(&root, &["tag", "trunk", "HEAD"]);
    git(&root, &["tag", "task/product", &initial]);
    merge(&root);
    let tip = git(&root, &["rev-parse", "refs/heads/task/product"]);
    let parents = git(&root, &["log", "-1", "--format=%P", "refs/heads/trunk"]);
    assert_eq!(parents, format!("{base} {tip}"));
    assert_eq!(read(&root, "product.txt"), "product");
}

#[test]
fn an_untracked_file_is_refused_by_name_even_when_git_hides_it() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    let base = git(&root, &["rev-parse", "trunk"]);
    git(&root, &["config", "status.showUntrackedFiles", "no"]);
    fs::create_dir(root.join("fresh")).unwrap();
    fs::write(root.join("fresh/forgotten.txt"), "forgotten").unwrap();
    let refused = delivered(&root);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    let named = refused.stderr.contains("fresh/forgotten.txt");
    assert!(named, "{}", refused.stderr);
    assert_eq!(git(&root, &["rev-parse", "trunk"]), base);
}

const LATE_COMMIT_HOOK: &str = r#"#!/bin/sh
test "$1" = committed || exit 0
branch=refs/heads/task/product
tip=$(git rev-parse "$branch")
test "$(git log -1 --format=%s "$tip")" != late || exit 0
late=$(git commit-tree "$tip^{tree}" -p "$tip" -m late)
git -c core.hooksPath=/dev/null update-ref "$branch" "$late"
"#;

#[test]
fn a_commit_added_after_the_gate_stays_on_the_branch() {
    let (_temp, root) = installed();
    let hook = ".agentrig/hooks/reference-transaction";
    let generated = read(&root, hook);
    fs::write(root.join(hook), LATE_COMMIT_HOOK).unwrap();
    let unhooked = ["-c", "core.hooksPath=/dev/null"];
    let late = ["commit", "-qam", "base hook adds a commit to the feature"];
    git(&root, &[&unhooked[..], &late].concat());
    git(
        &root,
        &[&unhooked[..], &["switch", "-c", "task/product"]].concat(),
    );
    restored(&root, hook, &generated);
    merge(&root);
    let subject = git(&root, &["log", "-1", "--format=%s", "task/product"]);
    assert_eq!(subject, "late");
    let checked = git(&root, &["rev-parse", "task/product~1"]);
    assert_eq!(git(&root, &["rev-parse", "trunk^2"]), checked);
    let merged = git(&root, &["log", "-1", "--format=%s", "trunk"]);
    assert_eq!(merged, "Merge branch 'task/product'");
}

#[test]
fn a_decision_changed_earlier_on_the_branch_is_refused_at_merge_and_at_the_next_commit() {
    let (_temp, root) = installed();
    let unhooked = ["-c", "core.hooksPath=/dev/null"];
    decide(&root.join("Ledger"));
    fs::write(root.join("mark.yaml"), MARK).unwrap();
    git(&root, &["add", "."]);
    git(
        &root,
        &[&unhooked[..], &["commit", "-qm", "record"]].concat(),
    );
    start(&root, "change");
    let changed = RECORD.replace("Решение\n\nText.", "Решение\n\nChanged.");
    fs::write(root.join("Ledger/Decisions/001.md"), changed).unwrap();
    describe_state(&root, "A test VAC.");
    git(&root, &["add", "."]);
    git(
        &root,
        &[&unhooked[..], &["commit", "-qm", "change"]].concat(),
    );
    let detail = "a committed choice or rule is not rewritten";
    let merged = delivered(&root);
    assert_eq!(merged.code, Some(1), "{}", merged.output());
    assert!(merged.output().contains(detail), "{}", merged.output());
    fs::write(root.join("other.txt"), "other\n").unwrap();
    describe_state(&root, "A test VAC.");
    git(&root, &["add", "."]);
    let committed = git_run(&root, &["commit", "-qm", "other"]);
    assert_ne!(committed.code, Some(0), "{}", committed.output());
    assert!(
        committed.output().contains(detail),
        "{}",
        committed.output()
    );
}
