// DECISION: D271
use crate::shared::testing::tests::{
    commit_identity, describe_state, git, initialized, invoke, synchronize,
};
use serde_json::{Value, json};
use std::{fs, path::Path};

const CLAUDE: &str = ".claude/settings.json";
const CODEX: &str = ".codex/hooks.json";

fn read(root: &Path, path: &str) -> Value {
    serde_json::from_slice(&fs::read(root.join(path)).unwrap()).unwrap()
}

fn write(root: &Path, path: &str, settings: &Value) {
    fs::write(
        root.join(path),
        serde_json::to_vec_pretty(settings).unwrap(),
    )
    .unwrap();
}

fn forget_tool_event(root: &Path, path: &str) {
    let mut settings = read(root, path);
    settings["hooks"]
        .as_object_mut()
        .unwrap()
        .shift_remove("PreToolUse");
    write(root, path, &settings);
}

fn project_route() -> Value {
    json!({"matcher": "startup", "hooks": [{"type": "command", "command": "echo project"}]})
}

#[test]
fn sync_replaces_the_rig_registrations_and_keeps_the_projects_entries() {
    let (_temp, root) = initialized();
    for path in [CLAUDE, CODEX] {
        let supplied = read(&root, path);
        let mut settings = supplied.clone();
        let rig = supplied["hooks"]["PreToolUse"][0]["hooks"][0].clone();
        let mut shared = project_route();
        shared["hooks"].as_array_mut().unwrap().push(rig);
        settings["permissions"] = json!({"allow": ["Read"]});
        settings["hooks"]["Stop"] = json!([shared]);
        settings["hooks"]["SessionStart"]
            .as_array_mut()
            .unwrap()
            .push(project_route());
        write(&root, path, &settings);
        forget_tool_event(&root, path);
        let synced = synchronize(&root);
        assert!(synced.contains(&format!("updated {path}\n")), "{synced}");
        let mut expected = supplied;
        expected["permissions"] = json!({"allow": ["Read"]});
        expected["hooks"]["Stop"] = json!([project_route()]);
        expected["hooks"]["SessionStart"]
            .as_array_mut()
            .unwrap()
            .push(project_route());
        assert_eq!(read(&root, path), expected, "{path}");
    }
    assert_eq!(
        synchronize(&root),
        "the generated files match the configuration\n"
    );
}

#[test]
fn sync_leaves_a_mod_the_user_switched_off_and_renews_its_source() {
    let (_temp, root) = initialized();
    let mut expected = read(&root, CLAUDE);
    let plugins = expected["enabledPlugins"].as_object_mut().unwrap();
    assert!(!plugins.is_empty());
    for choice in plugins.values_mut() {
        *choice = json!(false);
    }
    let mut settings = expected.clone();
    settings["extraKnownMarketplaces"]["agentrig"] = json!({"source": "moved"});
    write(&root, CLAUDE, &settings);
    synchronize(&root);
    assert_eq!(read(&root, CLAUDE), expected);
}

#[test]
fn sync_refuses_a_registration_it_cannot_read_and_writes_nothing() {
    let (_temp, root) = initialized();
    forget_tool_event(&root, CLAUDE);
    let outdated = read(&root, CLAUDE);
    fs::write(root.join(CODEX), "{").unwrap();
    let synced = invoke(&root, &["sync"]);
    assert_eq!(synced.code, Some(2), "{}", synced.output());
    assert!(synced.stderr.contains(CODEX), "{}", synced.output());
    assert_eq!(read(&root, CLAUDE), outdated);
}

fn unhooked(root: &Path, message: &str) {
    git(root, &["add", "."]);
    let silenced = ["-c", "core.hooksPath=/dev/null"];
    git(root, &[&silenced[..], &["commit", "-qm", message]].concat());
}

#[test]
fn in_both_modes_a_changed_registration_waits_for_the_users_approval() {
    for mode in ["slave", "master"] {
        let (_temp, root) = initialized();
        git(&root, &["switch", "-qc", "feature/RIG-1-registrations"]);
        commit_identity(&root);
        unhooked(&root, "installed");
        forget_tool_event(&root, CLAUDE);
        for args in [["approve"], [mode]] {
            let run = invoke(&root, &args);
            assert_eq!(run.code, Some(0), "{mode}: {}", run.output());
        }
        unhooked(&root, "outdated");
        describe_state(&root, "A test VAC.");
        synchronize(&root);
        git(&root, &["add", "."]);
        let refused = invoke(&root, &["guard-commit"]);
        assert_eq!(refused.code, Some(1), "{mode}: {}", refused.output());
        assert!(
            refused.stderr.contains(CLAUDE),
            "{mode}: {}",
            refused.output()
        );
        let approved = invoke(&root, &["approve"]);
        assert_eq!(approved.code, Some(0), "{mode}: {}", approved.output());
        let accepted = invoke(&root, &["guard-commit"]);
        assert_eq!(accepted.code, Some(0), "{mode}: {}", accepted.output());
    }
}
