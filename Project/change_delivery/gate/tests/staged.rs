use super::{gated, stage_an_oversized_source};
use crate::shared::testing::tests::{
    FAIL, GATE, REPAIR, Run, commit_identity, git, git_run, invoke, project, rerun, write,
};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const NOISY: &str = "[sh, -c, 'echo hidden; echo shown; exit 3']
  output: {failure: {tail: 1}}";
const TEXT: &str = "src/text.txt";

fn observing(command: &str) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let commands = format!("observe:\n  argv: {command}\n");
    let check = format!("- id: observe\n  kind: command\n  command: observe\n  skill: {REPAIR}\n");
    project(&root, &commands, &check);
    write(&root, TEXT, "text\n");
    git(&root, &["init", "-q", "-b", "trunk"]);
    commit_identity(&root);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "initial"]);
    (temp, root)
}

fn staged(root: &Path, code: i32) -> Run {
    let result = invoke(root, &["check", "--staged"]);
    assert_eq!(result.code, Some(code), "{}", result.output());
    result
}

#[test]
fn staged_gate_uses_staged_configuration() {
    let (_temp, root) = gated();
    stage_an_oversized_source(&root);
    let lint = root.join("lint.yaml");
    let relaxed = fs::read_to_string(&lint)
        .unwrap()
        .replace("error: 60", "error: 100");
    fs::write(&lint, relaxed).unwrap();
    let working = invoke(&root, &["check"]);
    assert_eq!(working.code, Some(0), "{}", working.output());
    let staged = invoke(&root, &["check", "--staged"]);
    assert_eq!(staged.code, Some(1), "{}", staged.output());
    assert!(staged.stdout.contains("exceeds 60"), "{}", staged.stdout);
}

#[test]
fn staged_command_log_outlives_the_exported_index() {
    let (_temp, root) = observing(NOISY);
    let result = staged(&root, 3);
    let (_, status) = result.stdout.split_once("observe: exit 3; log: ").unwrap();
    let log = Path::new(status.lines().next().unwrap());
    assert!(log.starts_with(root.join(".runtime")), "{}", log.display());
    let output = fs::read_to_string(log.join("stdout.log")).unwrap();
    assert_eq!(output, "hidden\nshown\n");
}

#[test]
fn staged_check_preserves_invalid_unstaged_configuration() {
    let (_temp, root) = gated();
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    let config = root.join(".agentrig/project.yaml");
    fs::write(&config, "invalid: [\n").unwrap();
    let result = invoke(&root, &["check", "--staged"]);
    assert_eq!(result.code, Some(0), "{}", result.output());
    assert_eq!(fs::read_to_string(config).unwrap(), "invalid: [\n");
}

#[test]
fn staged_diagnostic_rerun_survives_export() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp
        .path()
        .canonicalize()
        .unwrap()
        .join("project with spaces");
    project(&root, FAIL, GATE);
    stage_an_oversized_source(&root);
    let result = invoke(&root, &["check", "--staged"]);
    assert_eq!(result.code, Some(1), "{}", result.output());
    for output in [&result.stdout, &result.stderr] {
        let repeated = rerun(output);
        assert_eq!(repeated.code, Some(1), "{}", repeated.output());
        assert!(
            repeated.stdout.contains("exceeds 60"),
            "{}",
            repeated.stdout
        );
    }
}

#[test]
fn a_file_only_announced_to_the_index_is_absent_from_the_staged_check() {
    let (_temp, root) = observing("[test, '!', -e, src/announced.txt]");
    write(&root, "src/announced.txt", "text\n");
    git(&root, &["add", "-N", "src/announced.txt"]);
    staged(&root, 0);
}

#[test]
fn a_staged_check_sees_the_files_a_sparse_checkout_leaves_out() {
    let (_temp, root) = observing("[test, -e, src/text.txt]");
    let sparse = ["sparse-checkout", "set", "--no-cone", "/*", "!/src/"];
    git(&root, &sparse);
    assert!(!root.join(TEXT).exists());
    staged(&root, 0);
}

#[test]
fn a_staged_check_reads_text_by_the_staged_attributes() {
    let (_temp, root) = observing("[cmp, src/text.txt, src/unconverted.md]");
    write(&root, "src/unconverted.md", "text\n");
    git(&root, &["add", "."]);
    write(&root, ".gitattributes", "*.txt text eol=crlf\n");
    staged(&root, 0);
    git(&root, &["add", ".gitattributes"]);
    fs::remove_file(root.join(".gitattributes")).unwrap();
    staged(&root, 1);
}

#[test]
fn a_file_that_a_check_adds_to_its_export_is_refused_unless_the_export_ignores_it() {
    let (_temp, root) = observing("[sh, -c, 'echo text > src/added.txt']");
    let refused = staged(&root, 2);
    let changed = "checked index inputs changed";
    assert!(refused.stderr.contains(changed), "{}", refused.stderr);
    write(&root, ".gitignore", "added.txt\n");
    staged(&root, 2);
    git(&root, &["add", ".gitignore"]);
    staged(&root, 0);
    git(&root, &["commit", "-qm", "ignored"]);
    for (revision, code) in [("HEAD~1", 2), ("HEAD", 0)] {
        let result = invoke(&root, &["check", "--revision", revision]);
        assert_eq!(result.code, Some(code), "{revision}: {}", result.output());
    }
}

#[test]
fn an_index_with_an_unresolved_conflict_is_refused() {
    let (_temp, root) = observing("[test, -e, guides]");
    for branch in ["ours", "theirs"] {
        git(&root, &["checkout", "-q", "-b", branch, "trunk"]);
        write(&root, TEXT, branch);
        git(&root, &["commit", "-qam", branch]);
    }
    assert_eq!(git_run(&root, &["merge", "ours"]).code, Some(1));
    let refused = staged(&root, 2);
    assert!(refused.stderr.contains("unmerged"), "{}", refused.stderr);
}
