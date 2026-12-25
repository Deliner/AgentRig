use crate::settings_model::project_model::VERSION;
use crate::system_access::fs_with_context::{Permissions, PermissionsExt};
use crate::tests::{git, invoke, rerun};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const CHANGES: [(&str, &str, &str, &str); 6] = [
    (
        ".claude/settings.json",
        "--agent claude-code",
        "--agent codex",
        "Claude Code registration",
    ),
    (
        ".codex/config.toml",
        "hooks = true",
        "hooks = false",
        "Codex registration",
    ),
    (
        ".codex/hooks.json",
        "SessionStart",
        "UnknownEvent",
        "Codex registration",
    ),
    (
        ".agentrig/hooks/pre-commit",
        "--staged",
        "--incorrect",
        "git hooks",
    ),
    (
        ".agentrig/commands.yaml",
        "python3",
        "missing-tool-xyz",
        "MISSING",
    ),
    (".agentrig/project.yaml", VERSION, "999.0.0", "project pins"),
];
const INCOMPATIBLE: &str = "installed binary: MISSING OR INCOMPATIBLE";

fn doctor(root: &Path) -> Option<i32> {
    invoke(root, &["doctor"]).code
}

fn diagnosed(root: &Path, expected: &str) {
    let result = invoke(root, &["doctor"]);
    let output = result.output();
    assert_ne!(result.code, Some(0), "{output}");
    assert!(output.contains(expected), "{expected}: {output}");
    let guided = result.stderr.contains(".agentrig/skills/repair/SKILL.md");
    assert!(guided, "{output}");
    let repeated = rerun(&result.stderr);
    assert_eq!(repeated.code, result.code, "{}", repeated.output());
    let reproduced = repeated.output().contains(expected);
    assert!(reproduced, "{expected}: {}", repeated.output());
}

fn executable(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

fn healthy() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    git(&root, &["init", "-q"]);
    let initialized = invoke(&root, &["init", "--key", "RIG"]);
    assert_eq!(initialized.code, Some(0), "{}", initialized.output());
    assert_eq!(doctor(&root), Some(0));
    (temp, root)
}

#[test]
fn doctor_reports_a_codex_configuration_that_is_not_text() {
    let (_temp, root) = healthy();
    fs::write(root.join(".codex/config.toml"), b"# \xe9\n").unwrap();
    diagnosed(&root, "Codex registration: MISSING OR CHANGED");
    diagnosed(&root, "Claude Code registration: registered");
}

#[test]
fn doctor_observes_registration_and_tools() {
    let (_temp, root) = healthy();
    for (name, before, after, expected) in CHANGES {
        let path = root.join(name);
        let original = fs::read_to_string(&path).unwrap();
        assert!(original.contains(before), "{name}: {original}");
        fs::write(&path, original.replace(before, after)).unwrap();
        diagnosed(&root, expected);
        fs::write(&path, original).unwrap();
    }
    let personal = root.join(".claude/settings.local.json");
    fs::write(&personal, "{\"disableAllHooks\": false}\n").unwrap();
    assert_eq!(doctor(&root), Some(0));
    fs::write(&personal, "{\"disableAllHooks\": true}\n").unwrap();
    diagnosed(&root, "Claude Code registration: MISSING");
    fs::remove_file(&personal).unwrap();
    let hook = root.join(".agentrig/hooks/pre-commit");
    executable(&hook, 0o644);
    assert_eq!(doctor(&root), Some(1));
    executable(&hook, 0o755);
    let binary = root.join(".agentrig/bin/agentrig");
    fs::write(&binary, "#!/bin/sh\necho agentrig 999.0.0\n").unwrap();
    let result = invoke(&root, &["doctor"]);
    assert_eq!(result.code, Some(1), "{}", result.output());
    assert!(result.stdout.contains(INCOMPATIBLE), "{}", result.stdout);
}
