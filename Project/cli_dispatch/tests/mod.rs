use crate::shared::testing::tests::{
    FAIL, GATE, REPAIR, hermetic, launch, project, rerun, run, worker,
};
use std::fs;

#[test]
fn standalone_failure_has_executable_guidance() {
    let unknown = GATE.replace("command: fail", "command: unknown");
    let failures: [(&[&str], &str); 2] = [(&["config-check"], &unknown), (&["run", "fail"], GATE)];
    for (args, checks) in failures {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        project(&root, FAIL, checks);
        let result = run(hermetic(worker()).args(args).current_dir(&root), "");
        assert_ne!(result.code, Some(0), "{args:?}: {}", result.output());
        assert!(
            result.stderr.contains(REPAIR),
            "{args:?}: {}",
            result.stderr
        );
        let repeated = rerun(&result.stderr);
        assert_eq!(
            repeated.code,
            result.code,
            "{args:?}: {}",
            repeated.output()
        );
    }
}

// DECISION: D278
#[test]
fn the_ledger_is_checked_only_as_a_configured_check() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, FAIL, GATE);
    let refused: [(&[&str], &str); 2] = [
        (&["memory-check"], "unknown command \"memory-check\""),
        (&["check", "--only", "ledger"], "unknown check ledger"),
    ];
    for (args, diagnostic) in refused {
        let result = run(hermetic(worker()).args(args).current_dir(&root), "");
        assert_ne!(result.code, Some(0), "{args:?}: {}", result.output());
        assert!(result.stderr.contains(diagnostic), "{}", result.stderr);
    }
    let help = run(hermetic(worker()).arg("--help").current_dir(&root), "");
    assert!(!help.stdout.contains("memory-check"), "{}", help.stdout);
    let former = "- id: ledger\n  kind: memory\n  skill: guides/repair/SKILL.md\n";
    project(&root, FAIL, former);
    let loaded = run(
        hermetic(worker()).arg("config-check").current_dir(&root),
        "",
    );
    assert_ne!(loaded.code, Some(0), "{}", loaded.output());
    let named = "unknown variant `memory`";
    assert!(loaded.stderr.contains(named), "{}", loaded.stderr);
}

#[test]
fn retry_survives_running_binary_replacement() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let replacing = "'cp worker worker.next; mv worker.next worker; exit 23'";
    project(&root, &FAIL.replace("exit 23", replacing), GATE);
    let executable = root.join("worker");
    fs::copy(worker(), &executable).unwrap();
    let result = run(&mut launch(&executable, &root, &["run", "fail"]), "");
    assert_eq!(result.code, Some(23), "{}", result.output());
    let repeated = rerun(&result.stderr);
    assert_eq!(repeated.code, Some(23), "{}", repeated.output());
}
