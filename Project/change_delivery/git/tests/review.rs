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
fn an_answer_survives_a_rebase_over_foreign_changes() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    reviewed(&root);
    git(&root, &["switch", "-q", "trunk"]);
    start(&root, "neighbour");
    commit(&root, "neighbour.txt", "neighbour");
    merge(&root);
    git(&root, &["switch", "-q", "task/product"]);
    let unhooked = ["-c", "core.hooksPath=/dev/null", "rebase", "-q", "trunk"];
    git(&root, &unhooked);
    merged(&root);
}
