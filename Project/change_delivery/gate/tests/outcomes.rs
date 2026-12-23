use super::{gated, large, stage_an_oversized_source};
use crate::shared::testing::tests::{
    FAIL, GATE, REPAIR, git, invoke, project, rerun, runtime, write,
};
use std::{
    fs,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const GRACEFUL: &str = r#"fail:
  argv: [sh, -c, 'trap "exit 0" TERM; echo > started; while :; do sleep 0.1; done']
"#;
const CANDIDATE: &str = "- id: candidate-lint
  kind: command
  command: candidate-lint
  skill: guides/repair/SKILL.md
- id: lint
  kind: lint
  skill: guides/repair/SKILL.md
";
const MANIFEST: &str = "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const NARROWING: &str = "pub fn narrow(value: u64) -> u32 {\n    value as u32\n}\n";
const CHECKED: &str =
    "pub fn narrow(value: u64) -> Option<u32> {\n    u32::try_from(value).ok()\n}\n";

// DECISION: D239
#[test]
fn the_lint_check_blocks_a_staged_clippy_finding() {
    let (_temp, root) = gated();
    write(
        &root,
        ".agentrig/rust.yaml",
        "rustflags: []\nmanifest: Cargo.toml\n",
    );
    write(&root, ".gitignore", ".runtime/\ntarget/\nCargo.lock\n");
    write(&root, "Cargo.toml", MANIFEST);
    write(&root, "clippy.toml", include_str!("../../../clippy.toml"));
    write(&root, "src/lib.rs", NARROWING);
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    write(&root, "src/lib.rs", CHECKED);
    let staged = invoke(&root, &["check", "--staged", "--only", "lint"]);
    assert_eq!(staged.code, Some(1), "{}", staged.output());
    let blocked = staged.stderr.contains("ERROR [lint]");
    let named = staged.stdout.contains("clippy::as_conversions");
    assert!(blocked && named, "{}", staged.output());
    let working = invoke(&root, &["check", "--only", "lint"]);
    assert_eq!(working.code, Some(0), "{}", working.output());
}

// DECISION: D217
#[test]
fn the_installed_lint_blocks_code_that_a_weakened_candidate_accepts() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let weakened = "candidate-lint:\n  argv: [sh, candidate.sh]\n";
    project(&root, weakened, CANDIDATE);
    fs::write(root.join("candidate.sh"), "exit 0\n").unwrap();
    stage_an_oversized_source(&root);
    let result = invoke(&root, &["check", "--staged"]);
    assert_eq!(result.code, Some(1), "{}", result.output());
    let accepted = result.stdout.contains("PASS [candidate-lint]");
    let refused = result.stderr.contains("ERROR [lint]");
    assert!(accepted && refused, "{}", result.output());
}

#[test]
fn gate_warns_on_a_failing_warning_check_and_blocks_on_an_error() {
    let (_temp, root) = gated();
    let warned = invoke(&root, &["check"]);
    assert_eq!(warned.code, Some(0), "{}", warned.output());
    let guided = warned.stderr.contains("WARNING [tests]") && warned.stderr.contains(REPAIR);
    assert!(guided, "{}", warned.stderr);
    large(&root, 61);
    let blocked = invoke(&root, &["check"]);
    assert_eq!(blocked.code, Some(1), "{}", blocked.output());
    let stopped =
        blocked.stderr.contains("ERROR [lint]") && !blocked.stderr.contains("WARNING [tests]");
    assert!(stopped, "{}", blocked.stderr);
}

#[test]
fn a_check_that_exits_cleanly_on_a_signal_does_not_pass() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, GRACEFUL, GATE);
    let mut gate = runtime(&root, &["check", "--only", "tests"]);
    gate.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let gate = gate.spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !root.join("started").exists() {
        assert!(Instant::now() < deadline, "the check did not start");
        thread::sleep(Duration::from_millis(10));
    }
    let signalled = Command::new("kill")
        .args(["-TERM", &gate.id().to_string()])
        .status()
        .unwrap();
    assert!(signalled.success());
    let ended = gate.wait_with_output().unwrap();
    let output = String::from_utf8_lossy(&ended.stdout);
    assert_eq!(ended.status.code(), Some(143), "{output}");
    assert!(!output.contains("PASS [tests]"), "{output}");
}

#[test]
fn missing_check_command_is_actionable() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let missing = FAIL.replace("[sh, -c, exit 23]", "[missing-worker-test-executable]");
    project(&root, &missing, GATE);
    let result = invoke(&root, &["check"]);
    assert_eq!(result.code, Some(0), "{}", result.output());
    let actionable = result.stderr.contains("cannot execute") && result.stderr.contains(REPAIR);
    assert!(actionable, "{}", result.stderr);
}

#[test]
fn targeted_rerun_keeps_warning_policy() {
    let (_temp, root) = gated();
    let result = invoke(&root, &["check", "--only", "tests"]);
    assert_eq!(result.code, Some(0), "{}", result.output());
    assert!(!result.stdout.contains("PASS [lint]"), "{}", result.stdout);
    let warned =
        result.stderr.contains("WARNING [tests]") && result.stderr.contains("**: exited 23");
    assert!(warned, "{}", result.stderr);
    let repeated = rerun(&result.stderr);
    assert_eq!(repeated.code, result.code, "{}", repeated.output());
    assert_eq!(repeated.stderr, result.stderr);
}

#[test]
fn a_project_without_checks_does_not_pass_the_gate() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, FAIL, "[]\n");
    let result = invoke(&root, &["check"]);
    assert_eq!(result.code, Some(2), "{}", result.output());
    let named = result
        .stderr
        .contains(".agentrig/checks.yaml configures no check");
    assert!(named, "{}", result.stderr);
}

#[test]
fn invalid_check_selection_runs_no_check() {
    let (_temp, root) = gated();
    let selections: [&[&str]; 4] = [
        &["check", "--only"],
        &["check", "--only", "unknown"],
        &["check", "--staged", "--staged"],
        &["check", "--only", "lint", "--only", "tests"],
    ];
    for selection in selections {
        let result = invoke(&root, selection);
        assert_eq!(result.code, Some(2), "{selection:?}: {}", result.output());
        assert!(
            !result.stdout.contains("PASS ["),
            "{selection:?}: {}",
            result.stdout
        );
    }
}
