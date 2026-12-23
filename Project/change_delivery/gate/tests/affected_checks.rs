use super::{evidence, merge, on_a_feature_branch, staged};
use crate::shared::testing::tests::{REPAIR, Run, configure, git, invoke};
use serde_json::Value;
use std::{fs, path::Path, path::PathBuf};
use tempfile::TempDir;

const TARGETS: &str = r#"test:
  argv: [sh, -c, 'echo "TARGETS=[$*]"', targets]
  accepts_args: true
"#;
const GROUPS: &str = "  affected:
  - {include: ['src/{a,kept}.rs'], targets: [tests/a, tests/shared]}
  - {include: ['src/{b,moved}.rs'], targets: [tests/b, tests/shared]}
  - {include: ['docs/**'], targets: []}
";
const EVERY_TEST: &str = "[]";

type Case = (
    &'static str,
    fn(&Path),
    fn(&Path) -> Run,
    Option<&'static str>,
);

const CASES: [Case; 8] = [
    ("edit", edit, staged, Some("[tests/a tests/shared]")),
    ("delete", delete, staged, Some("[tests/a tests/shared]")),
    (
        "rename",
        rename,
        staged,
        Some("[tests/a tests/b tests/shared]"),
    ),
    ("unknown", unknown, staged, Some(EVERY_TEST)),
    ("docs", docs, staged, None),
    ("unstaged", unstaged, staged, Some("[tests/a tests/shared]")),
    ("full", edit, full, Some(EVERY_TEST)),
    ("merge", edit, merge, Some("[tests/a tests/shared]")),
];

fn affected_project() -> (TempDir, PathBuf) {
    let check = format!("- id: tests\n  kind: command\n  command: test\n  skill: {REPAIR}\n");
    let (temp, root) = on_a_feature_branch(TARGETS, &(check + GROUPS));
    fs::write(root.join("src/a.rs"), "before\n").unwrap();
    fs::write(root.join("src/b.rs"), "before\n").unwrap();
    fs::write(root.join("src/kept.rs"), "kept\n").unwrap();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("docs/guide.md"), "before\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "base"]);
    (temp, root)
}

fn stage(root: &Path) {
    git(root, &["add", "-A"]);
}

fn edit(root: &Path) {
    fs::write(root.join("src/a.rs"), "changed\n").unwrap();
    stage(root);
}

fn delete(root: &Path) {
    fs::remove_file(root.join("src/a.rs")).unwrap();
    stage(root);
}

fn rename(root: &Path) {
    fs::rename(root.join("src/a.rs"), root.join("src/moved.rs")).unwrap();
    stage(root);
}

fn unknown(root: &Path) {
    fs::write(root.join("unknown.txt"), "new\n").unwrap();
    stage(root);
}

fn docs(root: &Path) {
    fs::write(root.join("docs/guide.md"), "changed\n").unwrap();
    stage(root);
}

fn unstaged(root: &Path) {
    edit(root);
    fs::write(root.join("src/b.rs"), "not staged\n").unwrap();
}

fn full(root: &Path) -> Run {
    invoke(root, &["check"])
}

fn reported(root: &Path) -> Value {
    let report = invoke(root, &["report"]);
    assert_eq!(report.code, Some(0), "{}", report.output());
    let (_, evidence) = report.stdout.split_once("Check evidence: ").unwrap();
    serde_json::from_str(evidence.lines().next().unwrap()).unwrap()
}

#[test]
fn a_staged_run_that_leaves_tools_to_the_merge_is_not_a_full_pass() {
    let (_temp, root) = affected_project();
    let tools = format!("- id: tools\n  kind: tools\n  skill: {REPAIR}\n");
    configure(&root, "checks", &tools);
    unknown(&root);
    let result = staged(&root);
    assert_eq!(result.code, Some(0), "{}", result.output());
    let report = reported(&root);
    assert_eq!(report["current"], true, "{report}");
    assert_eq!(report["full_gate_passed"], false, "{report}");
}

#[test]
fn a_merge_is_refused_while_a_sparse_checkout_leaves_out_files_of_the_branch() {
    let (_temp, root) = affected_project();
    let base = git(&root, &["rev-parse", "HEAD"]);
    edit(&root);
    let sparse = ["sparse-checkout", "set", "--no-cone", "/*", "!/docs/"];
    git(&root, &sparse);
    assert!(!root.join("docs/guide.md").exists());
    let refused = merge(&root);
    assert_eq!(refused.code, Some(2), "{}", refused.output());
    for named in ["docs/guide.md", "git sparse-checkout disable"] {
        assert!(refused.stderr.contains(named), "{}", refused.stderr);
    }
    assert!(!refused.stdout.contains("TARGETS="), "{}", refused.stdout);
    assert_eq!(git(&root, &["rev-parse", "trunk"]), base);
    git(&root, &["sparse-checkout", "disable"]);
    let merged = invoke(&root, &["feature-merge"]);
    assert_eq!(merged.code, Some(0), "{}", merged.output());
}

#[test]
fn affected_groups_select_commit_and_merge_targets() {
    for (name, change, check, targets) in CASES {
        let (_temp, root) = affected_project();
        change(&root);
        let result = check(&root);
        assert_eq!(result.code, Some(0), "{name}: {}", result.output());
        let expected = targets.map(|targets| format!("TARGETS={targets}"));
        let ran = result.stdout.lines().find(|line| line.contains("TARGETS="));
        assert_eq!(ran, expected.as_deref(), "{name}: {}", result.stdout);
        let full = targets == Some(EVERY_TEST);
        let record = evidence(&root);
        assert_eq!(record["selective"], !full, "{name}: {record}");
        assert_eq!(reported(&root)["full_gate_passed"], full, "{name}");
    }
}
