// DECISION: D238
use super::consumer::LEDGER;
use crate::tests::{
    Run, commit_identity, configure, git, invoke, listed, python_path, run, runtime,
};
use std::{fs, path::Path, path::PathBuf};
use tempfile::TempDir;

const MANIFEST: &str = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const COMMAND: &str = "test:
  purpose: Run the project library tests
  argv: [cargo, test, --manifest-path, Project/Cargo.toml, --target-dir, target, --lib, --]
  accepts_args: true
";
const DETAIL: &str = "# I001\n\n## Predicate\n\nDoubles correctly.\n\n## Oracle\n\nRun I001.\n\n## Почему\n\nText.\n";

pub struct Runner {
    language: &'static str,
    runner: &'static str,
    check: &'static str,
    target: &'static str,
    file: &'static str,
    function: &'static str,
    marker: &'static str,
    pub valid: &'static str,
    misbound: &'static [&'static str],
    missing: &'static str,
    undiscoverable: &'static str,
    undiscovered: &'static str,
    discovery: &'static str,
}

pub const PYTEST: Runner = Runner {
    language: "python",
    runner: "pytest",
    check: "tests",
    target: "Project/tests/test_sample.py::test_doubles",
    file: "Project/tests/test_sample.py",
    function: "test_doubles",
    marker: "# INVARIANT: I001",
    valid: "# INVARIANT: I001\ndef test_doubles():\n    pass\n",
    misbound: &[
        "# INVARIANT: I001\ndef unrelated():\n    pass\n",
        "class Other:\n    # INVARIANT: I001\n    def test_doubles(self):\n        pass\n",
    ],
    missing: "marked oracle function",
    undiscoverable: "__test__ = False\n# INVARIANT: I001\ndef test_doubles():\n    pass\n",
    undiscovered: "test discovery failed",
    discovery: "--collect-only",
};

const CARGO: Runner = Runner {
    language: "rust",
    runner: "cargo",
    check: "rust-test",
    target: "feature::tests::doubles",
    file: "Project/src/feature/tests/mod.rs",
    function: "doubles",
    marker: "// INVARIANT: I001",
    valid: "// INVARIANT: I001\n#[test]\nfn doubles() {}\n",
    misbound: &["// INVARIANT: I001\nfn unrelated() {}\n"],
    missing: "marked oracle function",
    undiscoverable: "#[cfg(any())]\n// INVARIANT: I001\n#[test]\nfn doubles() {}\n",
    undiscovered: "was not discovered",
    discovery: "--list",
};

pub fn project(runner: &Runner, tests: &str) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    git(&root, &["init", "-q", "-b", "trunk"]);
    write(&root, runner, tests);
    let args = ["init", "--key", "RIG", "--language", runner.language];
    let initialized = invoke(&root, &args);
    assert_eq!(initialized.code, Some(0), "{}", initialized.output());
    let crate_root = runner.runner == "cargo";
    if crate_root {
        configure(&root, "commands", COMMAND);
        fs::create_dir_all(root.join("Project/src/feature")).unwrap();
        fs::write(root.join("Project/Cargo.toml"), MANIFEST).unwrap();
        fs::write(root.join("Project/src/lib.rs"), "mod feature;\n").unwrap();
        let module = root.join("Project/src/feature/mod.rs");
        fs::write(module, "#[cfg(test)]\nmod tests;\n").unwrap();
    }
    bind(&root, runner, runner.target);
    let index = root.join("Ledger/Invariants.md");
    let row = format!(
        "| [I001](Invariants/001.md) | Doubles correctly | [{}](../{}) |\n",
        runner.function, runner.file
    );
    listed(&index, &row, "I002");
    fs::create_dir_all(root.join("Ledger/Invariants")).unwrap();
    fs::write(root.join("Ledger/Invariants/001.md"), DETAIL).unwrap();
    (temp, root)
}

fn bind(root: &Path, runner: &Runner, target: &str) {
    let oracle = format!(
        "I001: {{check: {}, runner: {}, target: '{target}'}}\n",
        runner.check, runner.runner
    );
    configure(root, "oracles", &oracle);
}

fn write(root: &Path, runner: &Runner, tests: &str) {
    crate::tests::write(root, runner.file, tests);
}

fn ledger_check(root: &Path) -> Run {
    run(runtime(root, LEDGER).env("PATH", python_path()), "")
}

fn rejected(root: &Path, expected: &str) {
    let checked = ledger_check(root);
    assert_eq!(checked.code, Some(2), "{expected}: {}", checked.output());
    assert!(
        checked.stderr.contains(expected),
        "{expected}: {}",
        checked.stderr
    );
}

// INVARIANT: I002
#[test]
fn invariant_oracle_must_name_a_discovered_test_carrying_its_marker() {
    for runner in [&PYTEST, &CARGO] {
        let (_temp, root) = project(runner, runner.valid);
        let checked = ledger_check(&root);
        assert_eq!(checked.code, Some(0), "{}", checked.output());
        let unmarked = runner.valid.replace(runner.marker, "");
        for misbound in runner.misbound {
            write(&root, runner, &format!("{misbound}{unmarked}"));
            rejected(&root, "marked oracle function");
        }
        write(&root, runner, runner.valid);
        bind(
            &root,
            runner,
            &runner.target.replacen("::", "::Missing::", 1),
        );
        rejected(&root, runner.missing);
        bind(&root, runner, runner.target);
        write(&root, runner, runner.undiscoverable);
        rejected(&root, runner.undiscovered);
        let jobs = invoke(&root, &["jobs"]);
        assert!(jobs.stdout.contains(runner.discovery), "{}", jobs.output());
    }
}

fn fork(root: &Path) {
    commit_identity(root);
    git(root, &["add", "."]);
    git(
        root,
        &["-c", "core.hooksPath=/dev/null", "commit", "-qm", "base"],
    );
    git(root, &["switch", "-q", "-c", "feature/change"]);
}

#[test]
fn an_edit_outside_the_linked_test_since_the_fork_keeps_the_invariant() {
    let (_temp, root) = project(&PYTEST, PYTEST.valid);
    fork(&root);
    let unchanged = ledger_check(&root);
    assert_eq!(unchanged.code, Some(0), "{}", unchanged.output());
    let other = format!("{}\ndef test_other():\n    pass\n", PYTEST.valid);
    write(&root, &PYTEST, &other);
    let edited = ledger_check(&root);
    assert_eq!(edited.code, Some(0), "{}", edited.output());
}

#[test]
fn a_committed_rule_is_not_rewritten_while_its_test_may_change() {
    let (_temp, root) = project(&PYTEST, PYTEST.valid);
    fork(&root);
    let stronger = PYTEST.valid.replace("pass", "assert 2 * 2 == 4");
    write(&root, &PYTEST, &stronger);
    let checked = ledger_check(&root);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
    let detail = root.join("Ledger/Invariants/001.md");
    fs::write(&detail, DETAIL.replace("Doubles correctly.", "Doubles.")).unwrap();
    rejected(&root, "I001: a committed choice or rule is not rewritten");
}

#[test]
fn a_cancelled_invariant_number_is_not_issued_again() {
    let (_temp, root) = project(&PYTEST, PYTEST.valid);
    let index = root.join("Ledger/Invariants.md");
    let recorded = fs::read_to_string(&index).unwrap();
    let cancelled: Vec<&str> = recorded
        .lines()
        .filter(|line| !line.starts_with("| [I001]"))
        .collect();
    fs::write(&index, cancelled.join("\n")).unwrap();
    let detail = root.join("Ledger/Invariants/001.md");
    fs::remove_file(&detail).unwrap();
    write(&root, &PYTEST, &PYTEST.valid.replace(PYTEST.marker, ""));
    fork(&root);
    fs::write(&index, recorded).unwrap();
    fs::write(&detail, DETAIL).unwrap();
    write(&root, &PYTEST, PYTEST.valid);
    rejected(&root, "the new record must be I002");
}

#[test]
fn pytest_oracle_rejects_a_repeated_name_and_accepts_parametrized_markers() {
    let repeated = format!("{}\ndef test_doubles():\n    pass\n", PYTEST.valid);
    let (_temp, root) = project(&PYTEST, &repeated);
    rejected(&root, "marked oracle function");
    let decorator = "@pytest.mark.parametrize(\"unused\", [1, 2])";
    let parametrized = PYTEST
        .valid
        .replace("test_doubles()", "test_doubles(unused)");
    for marked in [
        format!("{}\n{decorator}", PYTEST.marker),
        format!("{decorator}\n{}", PYTEST.marker),
    ] {
        let tests = parametrized.replace(PYTEST.marker, &marked);
        write(&root, &PYTEST, &format!("import pytest\n{tests}"));
        let checked = ledger_check(&root);
        assert_eq!(checked.code, Some(0), "{tests}: {}", checked.output());
    }
}

#[test]
fn cargo_oracle_rejects_another_scope_a_partial_segment_and_a_repeated_name() {
    let unmarked = "#[test]\nfn doubles() {}\n";
    let other = "mod other {\n    // INVARIANT: I001\n    fn doubles() {}\n}\n";
    let partial = "// INVARIANT: I001\nfn oubles() {}\n";
    for tests in [
        other.to_owned() + unmarked,
        partial.to_owned(),
        CARGO.valid.to_owned() + unmarked,
    ] {
        let (_temp, root) = project(&CARGO, &tests);
        rejected(&root, "marked oracle function");
    }
}

#[test]
fn cargo_oracle_rejects_a_marked_function_named_like_a_test_of_another_crate() {
    let (_temp, root) = project(&CARGO, "// INVARIANT: I001\nfn doubles() {}\n");
    let whole = COMMAND.replace("--lib", "--workspace, --lib");
    configure(&root, "commands", &whole);
    let twin = MANIFEST.replace("sample", "twin");
    let workspace = format!("{MANIFEST}\n[workspace]\nmembers = [\"twin\"]\n");
    let tested = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn doubles() {}\n}\n";
    for (path, text) in [
        ("Project/Cargo.toml", workspace.as_str()),
        ("Project/twin/Cargo.toml", twin.as_str()),
        ("Project/twin/src/lib.rs", "mod feature;\n"),
        ("Project/twin/src/feature.rs", tested),
    ] {
        crate::tests::write(&root, path, text);
    }
    rejected(&root, "without a test attribute");
    write(&root, &CARGO, CARGO.undiscoverable);
    let shared = "Project/twin/src/feature.rs holds another test at the path";
    rejected(&root, shared);
    write(&root, &CARGO, CARGO.valid);
    let renamed = tested.replace("doubles", "triples");
    crate::tests::write(&root, "Project/twin/src/feature.rs", &renamed);
    let checked = ledger_check(&root);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
}

#[test]
fn an_invariant_keeps_the_title_it_was_committed_with() {
    let (_temp, root) = project(&PYTEST, PYTEST.valid);
    let detail = root.join("Ledger/Invariants/001.md");
    let titled = DETAIL.replace("# I001", "# I001 — Doubling holds");
    fs::write(&detail, &titled).unwrap();
    fork(&root);
    let checked = ledger_check(&root);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
    fs::write(&detail, titled.replace("holds", "is void")).unwrap();
    rejected(&root, "I001: a committed choice or rule is not rewritten");
    let caveat = titled.replace("## Predicate", "Void since spring.\n\n## Predicate");
    fs::write(&detail, caveat).unwrap();
    rejected(&root, "only empty lines stand between the heading");
}

#[test]
fn cargo_oracle_accepts_a_test_of_any_member_and_target_when_a_script_calls_cargo() {
    let member = MANIFEST.replace("sample", "one");
    let joining = format!("{MANIFEST}[workspace]\nmembers = [\"one\"]\n");
    let script = "test:\n  purpose: Run the tests\n  argv: [sh, tooling/test.sh, Project/Cargo.toml]\n  cwd: Project\n  accepts_args: true\n";
    for file in ["Project/one/src/lib.rs", "Project/one/benches/speed.rs"] {
        let of_a_member = Runner {
            file,
            target: "doubles",
            ..CARGO
        };
        let (_temp, root) = project(&of_a_member, CARGO.valid);
        crate::tests::write(&root, "Project/Cargo.toml", &joining);
        crate::tests::write(&root, "Project/one/Cargo.toml", &member);
        crate::tests::write(&root, "Project/tooling/test.sh", "echo 'doubles: test'\n");
        rejected(
            &root,
            "no crate root of the manifest that command test names",
        );
        configure(&root, "commands", script);
        let checked = ledger_check(&root);
        assert_eq!(checked.code, Some(0), "{file}: {}", checked.output());
    }
}

#[test]
fn cargo_oracle_rejects_a_marked_test_in_a_file_its_target_does_not_reach() {
    let elsewhere = Runner {
        file: "Project/src/other.rs",
        ..CARGO
    };
    let marked =
        "#[cfg(test)]\nmod tests {\n    // INVARIANT: I001\n    #[test]\n    fn doubles() {}\n}\n";
    let (_temp, root) = project(&elsewhere, marked);
    let crate_root = "Project/src/lib.rs";
    crate::tests::write(&root, crate_root, "mod feature;\nmod other;\n");
    write(&root, &CARGO, "#[test]\nfn doubles() {}\n");
    rejected(&root, "marked oracle function");
    let detached = "Project/src/detached.rs";
    crate::tests::write(&root, detached, marked);
    let index = root.join("Ledger/Invariants.md");
    let linked = fs::read_to_string(&index)
        .unwrap()
        .replace(elsewhere.file, detached);
    fs::write(&index, linked).unwrap();
    rejected(
        &root,
        "no crate root of the manifest that command test names reaches",
    );
}
