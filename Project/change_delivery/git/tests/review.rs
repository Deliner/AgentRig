use super::{answer, commit, committed, installed, merge, reviewed, start};
use crate::tests::{configure, git, invoke, write};
use std::path::Path;

const GUIDE: &str = "just skill review-branch";

fn refused(root: &Path, named: &[&str]) {
    let base = git(root, &["rev-parse", "trunk"]);
    let tip = git(root, &["rev-parse", "HEAD"]);
    let refused = invoke(root, &["feature-merge"]);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    for name in named.iter().chain(&[GUIDE]) {
        assert!(refused.stderr.contains(name), "{name}: {}", refused.stderr);
    }
    assert_eq!(git(root, &["rev-parse", "trunk"]), base);
    assert_eq!(git(root, &["rev-parse", "HEAD"]), tip);
}

fn merged(root: &Path) {
    let merged = invoke(root, &["feature-merge"]);
    assert_eq!(merged.code, Some(0), "{}", merged.output());
}

fn kept(root: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        write(root, name, text);
    }
    let kept = committed(root, "kept");
    assert_eq!(kept.code, Some(0), "{}", kept.output());
}

#[test]
fn a_branch_merges_only_with_an_answer_on_its_last_change() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    refused(&root, &["no agent has reviewed this branch"]);
    let older = git(&root, &["rev-parse", "HEAD"]);
    reviewed(&root);
    commit(&root, "later.txt", "later");
    refused(&root, &["older commit", &older, "later.txt"]);
    reviewed(&root);
    merged(&root);
}

#[test]
fn an_answer_that_names_no_full_commit_is_refused() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    let tip = git(&root, &["rev-parse", "HEAD"]);
    answer(&root, "No findings.\n");
    refused(&root, &["no agent has reviewed this branch"]);
    for (named, cause) in [
        ("0".repeat(40).as_str(), "no commit here"),
        (&tip[..12], "full commit hash"),
        ("HEAD", "full commit hash"),
    ] {
        answer(&root, &format!("Reviewed: {named}\n"));
        let output = invoke(&root, &["feature-merge"]);
        assert_eq!(output.code, Some(2), "{}", output.output());
        assert!(output.stderr.contains(cause), "{}", output.stderr);
    }
}

#[test]
fn cards_and_ordinary_documents_need_no_answer_and_do_not_outdate_one() {
    let (_temp, root) = installed();
    let documents = [
        ("docs/guide.md", "# Guide\n"),
        ("Ledger/Drafts/RIG-300.md", "# RIG-300 — Name each key\n"),
    ];
    start(&root, "documents");
    kept(&root, &documents);
    merged(&root);
    start(&root, "product");
    commit(&root, "product.txt", "product");
    reviewed(&root);
    kept(&root, &[("docs/guide.md", "# Longer guide\n")]);
    merged(&root);
}

#[test]
fn a_skill_and_agent_instructions_need_an_answer_as_code_does() {
    for name in [
        ".agentrig/skills/own/SKILL.md",
        ".agentrig/skills/repair/references/detail.md",
        "docs/AGENTS.md",
        "docs/AGENTS.override.md",
        "CLAUDE.local.md",
        ".claude/agents/reader.md",
        "docs/.claude/rules/words.md",
    ] {
        let (_temp, root) = installed();
        start(&root, "instructions");
        write(&root, name, "Say it at once.\n");
        git(&root, &["add", name]);
        let unhooked = ["-c", "core.hooksPath=/dev/null", "commit", "-qm", "words"];
        git(&root, &unhooked);
        refused(&root, &["no agent has reviewed this branch"]);
    }
}

#[test]
fn a_new_pin_does_not_outdate_an_answer() {
    let (_temp, root) = installed();
    configure(&root, "git", "pin: stable.txt\n");
    let older = git(&root, &["rev-parse", "HEAD"]);
    write(&root, "stable.txt", &format!("{older}\n"));
    git(&root, &["add", "."]);
    let unhooked = ["-c", "core.hooksPath=/dev/null", "commit", "-qm"];
    git(&root, &[&unhooked[..], &["pin"]].concat());
    start(&root, "product");
    commit(&root, "product.txt", "product");
    reviewed(&root);
    let newer = git(&root, &["rev-parse", "HEAD"]);
    write(&root, "stable.txt", &format!("{newer}\n"));
    git(&root, &["add", "stable.txt"]);
    git(&root, &[&unhooked[..], &["newer pin"]].concat());
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    let output = invoke(&root, &["feature-merge"]);
    let integrated = output.stdout.contains("merged task/product");
    assert!(integrated, "{}", output.output());
}

#[test]
fn an_unknown_commit_beside_a_valid_answer_does_not_refuse_it() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    reviewed(&root);
    let unknown = format!("Reviewed: {}\n", "0".repeat(40));
    kept(
        &root,
        &[("Ledger/Drafts/RIG-299/results/older.md", &unknown)],
    );
    merged(&root);
}

fn lines(first: &str, last: &str) -> String {
    let middle = "line\n".repeat(20);
    format!("{first}\n{middle}{last}\n")
}

fn rebased_over(root: &Path, product: &str, neighbour: &str) {
    start(root, "ground");
    commit(root, "shared.txt", &lines("first", "last"));
    merge(root);
    start(root, "product");
    commit(root, "shared.txt", product);
    reviewed(root);
    git(root, &["switch", "-q", "trunk"]);
    start(root, "neighbour");
    commit(root, "shared.txt", neighbour);
    commit(root, "neighbour.txt", "neighbour");
    merge(root);
    git(root, &["switch", "-q", "task/product"]);
    let unhooked = ["-c", "core.hooksPath=/dev/null", "rebase", "-q"];
    let mine = ["-X", "theirs", "trunk"];
    git(root, &[&unhooked[..], &mine].concat());
}

#[test]
fn an_answer_survives_a_rebase_over_changes_of_other_places() {
    let (_temp, root) = installed();
    rebased_over(
        &root,
        &lines("product", "last"),
        &lines("first", "neighbour"),
    );
    merged(&root);
    let text = std::fs::read_to_string(root.join("shared.txt")).unwrap();
    assert_eq!(text, lines("product", "neighbour"));
}

#[test]
fn a_change_after_the_rebase_outdates_an_answer() {
    let (_temp, root) = installed();
    rebased_over(
        &root,
        &lines("product", "last"),
        &lines("first", "neighbour"),
    );
    commit(&root, "shared.txt", &lines("later", "neighbour"));
    refused(&root, &["older commit", "shared.txt"]);
}

#[test]
fn a_settled_conflict_outdates_an_answer() {
    let (_temp, root) = installed();
    rebased_over(
        &root,
        &lines("product", "last"),
        &lines("neighbour", "neighbour"),
    );
    refused(&root, &["older commit", "shared.txt"]);
}

#[test]
fn a_settled_conflict_of_a_binary_file_outdates_an_answer() {
    let (_temp, root) = installed();
    rebased_over(
        &root,
        &lines("product\0", "last"),
        &lines("neighbour\0", "last"),
    );
    refused(&root, &["older commit", "shared.txt"]);
}

#[test]
fn a_reviewed_change_that_the_rebase_drops_refuses_the_merge() {
    let (_temp, root) = installed();
    let unhooked = |args: &[&str]| {
        let hooks = ["-c", "core.hooksPath=/dev/null"];
        git(&root, &[&hooks[..], args].concat());
    };
    let advance = |name: &str| {
        git(&root, &["switch", "-q", "trunk"]);
        write(&root, name, "neighbour\n");
        git(&root, &["add", name]);
        unhooked(&["commit", "-qm", name]);
        git(&root, &["switch", "-q", "task/product"]);
    };
    start(&root, "product");
    commit(&root, "limit.txt", "limit 10\n");
    advance("first.txt");
    unhooked(&["merge", "-q", "--no-ff", "--no-commit", "trunk"]);
    write(&root, "limit.txt", "limit 20\n");
    git(&root, &["add", "limit.txt"]);
    unhooked(&["commit", "-qm", "merge trunk"]);
    reviewed(&root);
    advance("second.txt");
    let base = git(&root, &["rev-parse", "trunk"]);
    let refused = invoke(&root, &["feature-merge"]);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    assert!(refused.stderr.contains("limit.txt"), "{}", refused.stderr);
    assert_eq!(git(&root, &["rev-parse", "trunk"]), base);
}

#[test]
fn a_settled_conflict_of_a_document_keeps_an_answer() {
    let (_temp, root) = installed();
    let unhooked = |args: &[&str]| {
        let hooks = ["-c", "core.hooksPath=/dev/null"];
        git(&root, &[&hooks[..], args].concat());
    };
    start(&root, "product");
    write(&root, "docs/guide.md", "# Product\n");
    commit(&root, "product.txt", "product");
    reviewed(&root);
    git(&root, &["switch", "-q", "trunk"]);
    write(&root, "docs/guide.md", "# Neighbour\n");
    git(&root, &["add", "docs/guide.md"]);
    unhooked(&["commit", "-qm", "neighbour"]);
    git(&root, &["switch", "-q", "task/product"]);
    unhooked(&["rebase", "-q", "-X", "theirs", "trunk"]);
    merged(&root);
}
