use super::{merge, on_a_feature_branch, staged};
use crate::shared::testing::tests::{FAIL, Run, git, write};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const COMMAND: &str = r#"test:
  argv: [sh, -c, 'echo "RAN=[$*]"', cargo, test]
  accepts_args: true
"#;
const CHECK: &str = "- id: tests
  kind: command
  command: test
  skill: guides/repair/SKILL.md
  affected:
  - {include: ['src/**'], targets: ['known::']}
";
const CHECKS: &str = ".agentrig/checks.yaml";
const ALL: &str = "  affected:";
const IDLE: &str = "  include: ['src/**', 'future/**']\n  affected:";
const NOTHING: &str = "include entry 'future/**' selects nothing in the project";
const LINT_CHECK: &str = "- id: lint\n  kind: lint\n  skill: guides/repair/SKILL.md\n";
const MANIFEST: &str = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n";
const TEST: &str = "#[test]\nfn runs() {}\n";
const UNSELECTED: &str = "the gate never selects it";
const DEAD: &str = "affected target known:: matches no test module";

type Gate = fn(&Path) -> Run;

const GATES: [Gate; 2] = [staged, merge];

fn mapped() -> (TempDir, PathBuf) {
    let (temp, root) = on_a_feature_branch(COMMAND, CHECK);
    write(&root, "Cargo.toml", MANIFEST);
    write(&root, "src/lib.rs", "mod known;\n");
    write(&root, "src/known.rs", TEST);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "base"]);
    (temp, root)
}

fn refused(change: fn(&Path), findings: &[&str]) {
    for gate in GATES {
        let (_temp, root) = mapped();
        change(&root);
        git(&root, &["add", "-A"]);
        let result = gate(&root);
        assert_eq!(result.code, Some(2), "{}", result.output());
        for finding in findings {
            assert!(result.stderr.contains(finding), "{}", result.stderr);
        }
        assert!(!result.stdout.contains("RAN="), "{}", result.stdout);
    }
}

fn add_an_unmapped_test(root: &Path) {
    write(root, "src/lib.rs", "mod known;\nmod added;\n");
    write(root, "src/added.rs", TEST);
}

fn rename_the_mapped_test(root: &Path) {
    write(root, "src/lib.rs", "mod renamed;\n");
    fs::rename(root.join("src/known.rs"), root.join("src/renamed.rs")).unwrap();
}

#[test]
fn a_commit_and_a_merge_refuse_a_test_that_no_group_selects() {
    refused(add_an_unmapped_test, &["src/added.rs", UNSELECTED]);
}

#[test]
fn a_commit_and_a_merge_refuse_a_target_that_names_no_test() {
    refused(rename_the_mapped_test, &["src/renamed.rs", DEAD]);
}

fn settled(root: &Path, path: &str, text: &str) {
    write(root, path, text);
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "settings"]);
    write(root, "src/known.rs", "#[test]\nfn still_runs() {}\n");
}

fn configure_an_idle_check(root: &Path) {
    settled(root, CHECKS, &CHECK.replace(ALL, IDLE));
}

fn configure_an_idle_group(root: &Path) {
    let idle = CHECK.replace("['src/**']", "['src/**', 'future/**']");
    settled(root, CHECKS, &idle);
}

fn leave_an_outdated_mark(root: &Path) {
    let marked = CHECK.replace("['src/**']", "['src/**'], empty: ['src/**']");
    settled(root, CHECKS, &marked);
}

#[test]
fn a_commit_and_a_merge_refuse_an_include_entry_that_selects_nothing() {
    refused(configure_an_idle_check, &[NOTHING]);
    refused(configure_an_idle_group, &[NOTHING]);
    refused(leave_an_outdated_mark, &["remove it from `empty`"]);
}

#[test]
fn a_commit_and_a_merge_refuse_a_lint_rule_entry_that_selects_nothing() {
    for gate in GATES {
        let (_temp, root) = on_a_feature_branch(FAIL, LINT_CHECK);
        let lint = fs::read_to_string(root.join("lint.yaml")).unwrap();
        let idle = lint.replace("include: [", "include: ['future/**', ");
        settled(&root, "lint.yaml", &idle);
        git(&root, &["add", "."]);
        let result = gate(&root);
        assert_ne!(result.code, Some(0), "{}", result.output());
        let output = result.output();
        assert!(output.contains(NOTHING), "{output}");
    }
}

#[test]
fn a_map_that_selects_every_test_runs_the_selected_ones() {
    let (_temp, root) = mapped();
    write(&root, "src/known.rs", "#[test]\nfn still_runs() {}\n");
    git(&root, &["add", "."]);
    let result = staged(&root);
    assert_eq!(result.code, Some(0), "{}", result.output());
    let ran = result.stdout.contains("RAN=[test known::]");
    assert!(ran, "{}", result.stdout);
}
