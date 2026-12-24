// DECISION: D191
use super::{STATE, commit, installed, merge, read, reviewed, start, written};
use crate::project_memory::state_template;
use crate::tests::{describe_state, git, git_run, invoke};
use std::fs;

#[test]
fn state_resets_after_each_feature_commit_and_reaches_the_base_empty() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    let template = state_template();
    assert_eq!(read(&root, STATE), template);
    let staged = git(&root, &["show", &format!(":{STATE}")]);
    assert_eq!(staged, template.trim_end());
    let committed = git(&root, &["show", &format!("HEAD:{STATE}")]);
    assert_ne!(committed, template.trim_end());
    merge(&root);
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
    assert_eq!(read(&root, STATE), template);
    let subject = git(&root, &["log", "-1", "--format=%s", "task/product"]);
    assert_eq!(subject, "Reset State before integration");
    let changed = ["diff", "--name-only", "task/product~1", "task/product"];
    assert_eq!(git(&root, &changed), STATE);
}

#[test]
fn a_series_of_picks_carries_every_commit_and_resets_state_after_the_last() {
    let (_temp, root) = installed();
    start(&root, "source");
    commit(&root, "first.txt", "first");
    commit(&root, "second.txt", "second");
    git(&root, &["switch", "-qf", "trunk"]);
    start(&root, "target");
    let picked = written(&root, "git cherry-pick task/source~1 task/source");
    assert_eq!(picked.code, Some(0), "{}", picked.output());
    let subjects = git(&root, &["log", "--format=%s", "trunk.."]);
    assert_eq!(subjects, "second.txt\nfirst.txt");
    assert_eq!(read(&root, STATE), state_template());
}

#[test]
fn notes_added_after_staging_stay_in_the_file_while_the_index_is_reset() {
    let (_temp, root) = installed();
    start(&root, "product");
    fs::write(root.join("product.txt"), "product").unwrap();
    describe_state(&root, "A test VAC.");
    let staged = read(&root, STATE);
    git(&root, &["add", "product.txt", STATE]);
    let noted = format!("{staged}\nThe next step.\n");
    fs::write(root.join(STATE), &noted).unwrap();
    let committed = git_run(&root, &["commit", "-qm", "product"]);
    assert_eq!(committed.code, Some(0), "{}", committed.output());
    let told = committed.output().contains("they stay in the file");
    assert!(told, "{}", committed.output());
    assert_eq!(read(&root, STATE), noted);
    let recorded = git(&root, &["show", &format!("HEAD:{STATE}")]);
    assert_eq!(recorded, staged.trim_end());
    let index = git(&root, &["show", &format!(":{STATE}")]);
    assert_eq!(index, state_template().trim_end());
}

#[test]
fn an_agent_amends_a_commit_only_with_its_state() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    let tip = git(&root, &["rev-parse", "HEAD"]);
    let described = git(&root, &["show", &format!("HEAD:{STATE}")]);
    let restore = format!("git restore --staged --worktree {STATE}");
    let refused = written(&root, "git commit --amend -qm reworded");
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    assert!(refused.output().contains(&restore), "{}", refused.output());
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), tip);
    for words in [restore.as_str(), "git commit --amend -qm reworded"] {
        let accepted = written(&root, words);
        assert_eq!(accepted.code, Some(0), "{words}: {}", accepted.output());
    }
    assert_eq!(git(&root, &["log", "-1", "--format=%s"]), "reworded");
    let kept = git(&root, &["show", &format!("HEAD:{STATE}")]);
    assert_eq!(kept, described);
}

#[test]
fn a_commit_of_named_files_does_not_pass_with_the_previous_state() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    let tip = git(&root, &["rev-parse", "HEAD"]);
    fs::write(root.join("product.txt"), "later").unwrap();
    let refused = git_run(&root, &["commit", "-qm", "later", "--", "product.txt"]);
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    let named = refused.stderr.contains("the State of the previous commit");
    assert!(named, "{}", refused.stderr);
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), tip);
    describe_state(&root, "A later VAC.");
    let described = ["commit", "-qm", "later", "--", "product.txt", STATE];
    git(&root, &described);
    assert_eq!(git(&root, &["show", "HEAD:product.txt"]), "later");
}

#[test]
fn integration_keeps_uncommitted_state_notes() {
    let (_temp, root) = installed();
    start(&root, "product");
    commit(&root, "product.txt", "product");
    reviewed(&root);
    let feature = git(&root, &["rev-parse", "HEAD"]);
    fs::write(root.join(STATE), "# State\n\nNotes of the next VAC.\n").unwrap();
    let refused = invoke(&root, &["feature-merge"]);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    let named = refused.stderr.contains("uncommitted notes");
    assert!(named, "{}", refused.stderr);
    assert_eq!(read(&root, STATE), "# State\n\nNotes of the next VAC.\n");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), feature);
    assert_eq!(git(&root, &["branch", "--show-current"]), "task/product");
}
