// DECISION: D246
use super::{DECISION, committed, installed, read, start};
use crate::shared::testing::tests::{configure, git, invoke};
use std::{fs, path::Path};

const COMMANDS: &str = ".agentrig/commands.yaml";
const KEPT: [&str; 7] = [
    "CLAUDE.md",
    "AGENTS.md",
    "Ledger/NorthStar.md",
    ".agentrig/hooks.yaml",
    ".agentrig/just/mode.just",
    ".claude/settings.json",
    ".codex/config.toml",
];

fn switched(root: &Path, mode: &str) {
    let switched = invoke(root, &[mode]);
    assert_eq!(switched.code, Some(0), "{}", switched.output());
}

fn excepted(root: &Path) {
    let row = "| [D001](Decisions/001.md) | Choice | [exception panic-path](../probe.yaml) |\n";
    let index = read(root, "Ledger/Decisions.md");
    fs::write(root.join("Ledger/Decisions.md"), format!("{index}{row}")).unwrap();
    fs::create_dir_all(root.join("Ledger/Decisions")).unwrap();
    fs::write(root.join("Ledger/Decisions/001.md"), DECISION).unwrap();
    let probe = "# DECISION: D001 panic-path\nkey: value\n";
    fs::write(root.join("probe.yaml"), probe).unwrap();
}

#[test]
fn in_master_protected_changes_and_new_exceptions_commit_without_approval_except_the_kept_files() {
    let (_temp, root) = installed();
    start(&root, "modes");
    switched(&root, "master");
    configure(
        &root,
        "commands",
        "extra:\n  purpose: Run more\n  argv: [sh, -c, 'true']\n",
    );
    let changed = committed(&root, "commands");
    assert_eq!(changed.code, Some(0), "{}", changed.output());
    excepted(&root);
    let exception = committed(&root, "exception");
    assert_eq!(exception.code, Some(0), "{}", exception.output());
    for path in KEPT {
        let text = fs::read_to_string(root.join(path)).unwrap_or_default();
        fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        fs::write(root.join(path), format!("{text}\n")).unwrap();
        let refused = committed(&root, path);
        assert_eq!(refused.code, Some(1), "{path}: {}", refused.output());
        assert!(refused.stderr.contains(path), "{path}: {}", refused.stderr);
        git(&root, &["reset", "-q", "--hard"]);
    }
    switched(&root, "slave");
    configure(
        &root,
        "commands",
        "later:\n  purpose: Run later\n  argv: [sh, -c, 'true']\n",
    );
    let refused = committed(&root, "slave");
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    assert!(refused.stderr.contains(COMMANDS), "{}", refused.stderr);
}
