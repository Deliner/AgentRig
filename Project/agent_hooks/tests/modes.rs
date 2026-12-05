// DECISION: D246
use super::{edit, pre_tool, project, respond, shell};
use crate::shared::testing::tests::invoke;
use serde_json::{Value, json};
use std::{fs, path::Path};

const REFUSAL: &str = "protected enforcement files";
const MODE: &str = ".cache/runtime/records/mode";
const SWITCHED: &str = "AgentRig is now in mode";

fn switched(root: &Path, mode: &str) {
    let switched = invoke(root, &[mode]);
    assert_eq!(switched.code, Some(0), "{}", switched.output());
}

fn in_session(root: &Path, mut event: Value) -> String {
    event["session_id"] = json!("modes");
    let output = respond(root, &event);
    let context = &output["hookSpecificOutput"]["additionalContext"];
    context.as_str().unwrap_or_default().to_owned()
}

fn called(root: &Path) -> String {
    in_session(
        root,
        pre_tool(root, "Bash", json!({"command": "just resume"})),
    )
}

#[test]
fn in_master_agents_change_protected_files_except_the_mode_and_standards_files() {
    let (_temp, root) = project();
    switched(&root, "master");
    for path in [
        ".agentrig/commands.yaml",
        ".agentrig/checks.yaml",
        ".agentrig/bin/agentrig",
        ".agentrig/just/delivery.just",
        "justfile",
    ] {
        assert!(!edit(&root, path).contains(REFUSAL), "{path}");
        let written = shell(&root, &format!("just write -- touch {path}"));
        assert!(!written.contains(REFUSAL), "{path}: {written}");
    }
    for path in [
        "CLAUDE.md",
        "AGENTS.md",
        "Ledger/NorthStar.md",
        ".agentrig/hooks/pre-commit",
        ".agentrig/hooks.yaml",
        ".claude/settings.json",
        ".codex/hooks.json",
        ".codex/config.toml",
        ".agentrig/just/mode.just",
        MODE,
        ".cache/runtime/records/compaction",
        ".git/config",
    ] {
        assert!(edit(&root, path).contains(REFUSAL), "{path}");
    }
    switched(&root, "slave");
    for path in [".agentrig/commands.yaml", "CLAUDE.md", MODE] {
        assert!(edit(&root, path).contains(REFUSAL), "{path}");
    }
}

// DECISION: D276
#[test]
fn an_invalid_configuration_keeps_the_edit_rights_of_the_mode() {
    let (_temp, root) = project();
    switched(&root, "master");
    fs::write(root.join(".agentrig/commands.yaml"), "read:\n  argv: []\n").unwrap();
    for path in [".agentrig/commands.yaml", ".agentrig/checks.yaml"] {
        assert_eq!(edit(&root, path), "", "{path}");
    }
    let closed = edit(&root, ".agentrig/hooks.yaml");
    for expected in ["protected .agentrig/hooks.yaml;", "ask the user"] {
        assert!(closed.contains(expected), "{expected}: {closed}");
    }
    assert!(closed.contains(".agentrig/checks.yaml, "), "{closed}");
    for path in ["Project/main.py", "CLAUDE.md"] {
        assert_eq!(edit(&root, path), closed, "{path}");
    }
    assert_eq!(shell(&root, "just run test"), closed);
    let project = root.join(".agentrig/project.yaml");
    let settings = fs::read_to_string(&project).unwrap();
    let aimed = settings.replace(".agentrig/lint.yaml", "CLAUDE.md");
    assert_ne!(aimed, settings);
    fs::write(&project, aimed).unwrap();
    assert!(edit(&root, "CLAUDE.md").contains("ask the user"));
    fs::write(&project, settings).unwrap();
    fs::write(root.join(MODE), "{").unwrap();
    let unknown = edit(&root, ".agentrig/checks.yaml");
    for expected in [
        ".agentrig/checks.yaml, .agentrig/hooks.yaml",
        "The mode counts as slave, because it could not be read",
    ] {
        assert!(unknown.contains(expected), "{expected}: {unknown}");
    }
}

#[test]
fn an_unreadable_mode_refuses_changes_of_files() {
    let (_temp, root) = project();
    fs::write(root.join(MODE), "{").unwrap();
    let refused = edit(&root, "README.md");
    assert!(refused.contains("could not read the mode"), "{refused}");
}

#[test]
fn the_session_start_names_the_mode_and_the_next_call_names_a_switch_once() {
    let (_temp, root) = project();
    let start = json!({"hook_event_name": "SessionStart", "source": "startup"});
    let started = in_session(&root, start.clone());
    assert!(started.contains("AgentRig is in mode slave"), "{started}");
    let quiet = called(&root);
    assert!(!quiet.contains(SWITCHED), "{quiet}");
    switched(&root, "master");
    let told = called(&root);
    assert!(told.contains(&format!("{SWITCHED} master")), "{told}");
    let again = called(&root);
    assert!(!again.contains(SWITCHED), "{again}");
    let restarted = in_session(&root, start);
    assert!(
        restarted.contains("AgentRig is in mode master"),
        "{restarted}"
    );
}
