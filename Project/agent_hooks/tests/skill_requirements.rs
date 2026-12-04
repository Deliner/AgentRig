// DECISION: D047
use super::{hook, pre_tool, project};
use crate::agent_hooks::dispatch;
use crate::shared::calling_agent::Agent;
use crate::shared::testing::configure;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn route(root: &Path, route: &str) {
    let path = root.join(".agentrig/hooks.yaml");
    let hooks = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        hooks.replacen("routes:\n", &format!("routes:\n{route}"), 1),
    )
    .unwrap();
}

fn answer(value: &Value) -> (&str, &str) {
    let output = &value["hookSpecificOutput"];
    let decision = output["permissionDecision"].as_str().unwrap_or("allow");
    let reason = output["permissionDecisionReason"].as_str();
    (
        decision,
        reason
            .or(output["additionalContext"].as_str())
            .unwrap_or(""),
    )
}

fn edit(root: &Path, path: &str) -> Value {
    hook(root, "Edit", json!({"file_path": path}))
}

#[test]
fn first_edit_in_an_area_stops_until_its_requirement_is_delivered() {
    let (_temp, root) = project();
    let first = edit(&root, "Project/agent_hooks/mod.rs");
    let (decision, message) = answer(&first);
    assert_eq!(decision, "deny");
    for expected in [
        "stopped this Edit call before it ran",
        "- Required: read and apply",
        "refactor-large-directory/SKILL.md for edit of Project/agent_hooks/mod.rs.",
        "Source: hooks.routes[0].",
    ] {
        assert!(message.contains(expected), "{expected}: {message}");
    }
    assert_eq!(edit(&root, "Project/agent_hooks/mod.rs"), Value::Null);
    assert_eq!(
        edit(&root, "Project/agent_hooks/shell_guard.rs"),
        Value::Null
    );
    assert_eq!(
        answer(&edit(&root, "Project/agent_hooks/tests/mod.rs")).0,
        "deny"
    );
    let compact = json!({"hook_event_name": "SessionStart", "source": "compact"});
    dispatch(&root, &compact, Agent::Codex).unwrap();
    assert_eq!(answer(&edit(&root, "Project/agent_hooks/mod.rs")).0, "deny");
}

// DECISION: D186
// DECISION: D188
#[test]
fn each_agent_is_sent_to_the_skill_through_its_own_directory() {
    for agent in Agent::ALL {
        let (_temp, root) = project();
        let event = pre_tool(
            &root,
            "Edit",
            json!({"file_path": "Ledger/Decisions/001.md"}),
        );
        let first = dispatch(&root, &event, agent).unwrap().unwrap();
        let (decision, message) = answer(&first);
        assert_eq!(decision, "deny", "{agent:?}");
        let skill = root.join(agent.skills()).join("norm-or-choice/SKILL.md");
        assert!(skill.is_file(), "{}", skill.display());
        let required = format!(
            "- Required: read and apply {} for edit of Ledger/Decisions/001.md. Source: hooks.routes[8].",
            skill.display()
        );
        assert!(message.contains(&required), "{agent:?}: {message}");
        assert_eq!(dispatch(&root, &event, agent).unwrap(), None, "{agent:?}");
    }
}

fn patched(files: &[&str]) -> String {
    let (_temp, root) = project();
    fs::write(
        root.join(".agentrig/skills/complexity-discipline/context-reminder.json"),
        r#"{"attention_interval_tokens": 100, "full_refresh_interval_tokens": 300}"#,
    )
    .unwrap();
    let transcript = root.join("transcript.jsonl");
    fs::write(&transcript, "").unwrap();
    let common = json!({"session_id": "s", "transcript_path": transcript, "cwd": root});
    let mut start = common.clone();
    start["hook_event_name"] = json!("SessionStart");
    dispatch(&root, &start, Agent::Codex).unwrap();
    let usage = json!({"type": "event_msg", "payload": {"type": "token_count",
        "info": {"last_token_usage": {"input_tokens": 400}}}});
    fs::write(&transcript, format!("{usage}\n")).unwrap();
    let patch: String = files
        .iter()
        .map(|file| format!("*** Update File: {file}\n"))
        .collect();
    let mut event = common;
    event["hook_event_name"] = json!("PreToolUse");
    event["tool_name"] = json!("apply_patch");
    event["tool_input"] = json!({"command": format!("*** Begin Patch\n{patch}*** End Patch")});
    let output = dispatch(&root, &event, Agent::Codex).unwrap().unwrap();
    let (decision, message) = answer(&output);
    assert_eq!(decision, "deny");
    message.replace(&root.display().to_string(), "ROOT")
}

#[test]
fn one_response_keeps_every_requirement_in_configured_order() {
    let files = [
        "Project/b/x.rs",
        "Ledger/Plan/RIG-7.md",
        "Project/a/y.rs",
        "Ledger/Archive/RIG-6.md",
        "Project/a/z.rs",
    ];
    let message = patched(&files);
    let mut reversed = files;
    reversed.reverse();
    assert_eq!(patched(&reversed), message);
    let architecture = "- Required: read and apply ROOT/.agents/skills/refactor-large-directory/SKILL.md for edit of Project/a/y.rs; edit of Project/a/z.rs; edit of Project/b/x.rs. Source: hooks.routes[0].";
    let plan = "- Guidance: read and apply ROOT/.agents/skills/edit-plan/SKILL.md for edit of Ledger/Plan/RIG-7.md; edit of Ledger/Archive/RIG-6.md. Source: hooks.routes[1], hooks.routes[2].";
    let refresh = message.find("COMPLEXITY_DISCIPLINE_FULL_REFRESH_REQUIRED");
    let positions = [refresh, message.find(architecture), message.find(plan)];
    assert!(positions.iter().all(Option::is_some), "{message}");
    assert!(positions.is_sorted(), "{message}");
}

#[test]
fn contradictory_route_order_is_rejected_until_repaired() {
    let (_temp, root) = project();
    let hooks = root.join(".agentrig/hooks.yaml");
    let valid = fs::read_to_string(&hooks).unwrap();
    route(
        &root,
        "- include: [Ledger/State.md]\n  skill: .agentrig/skills/edit-state/SKILL.md\n",
    );
    let denied = edit(&root, "Project/main.py");
    let (decision, message) = answer(&denied);
    assert_eq!(decision, "deny");
    let conflict = ".agentrig/hooks.yaml: hooks.routes[0] and hooks.routes[7] order .agentrig/skills/edit-state/SKILL.md both before and after .agentrig/skills/refactor-large-directory/SKILL.md (hooks.routes[1])";
    assert!(message.contains(conflict), "{message}");
    assert_eq!(edit(&root, ".agentrig/hooks.yaml"), denied);
    fs::write(&hooks, valid).unwrap();
    assert_eq!(edit(&root, "README.md"), Value::Null);
}

#[test]
fn read_only_catalog_commands_carry_no_shell_guidance() {
    let (_temp, root) = project();
    let read = json!({"command": "just run read -- git status"});
    assert_eq!(hook(&root, "Bash", read), Value::Null);
    let write = hook(
        &root,
        "Bash",
        json!({"command": "just run write -- git add x"}),
    );
    let (decision, message) = answer(&write);
    assert_eq!(decision, "allow");
    assert!(message.contains("for opaque shell write"), "{message}");
}

// DECISION: D196
#[test]
fn path_program_writes_name_only_the_routes_their_paths_reach() {
    let (_temp, root) = project();
    let write = |command: &str| {
        let response = hook(&root, "Bash", json!({"command": command}));
        answer(&response).1.to_owned()
    };
    assert_eq!(write("just write -- mkdir -p Project/data"), "");
    let plan = write("just write -- rm Ledger/Plan/001.md");
    let named = "edit-plan/SKILL.md for shell write of Ledger/Plan/001.md.";
    assert!(plan.contains(named), "{plan}");
    assert!(!plan.contains("edit-backlog"), "{plan}");
    let trees = [
        ("edit-plan", "Ledger/Plan"),
        ("edit-backlog", "Ledger/Backlog"),
        ("edit-decisions", "Ledger/Decisions"),
        ("edit-invariants", "Ledger/Invariants"),
        ("edit-state", "Ledger/State.md"),
    ];
    let removed = trees.map(|(_, tree)| tree).join(" ");
    let tree = write(&format!("just run write -- rm -r {removed}"));
    for (skill, path) in trees {
        let named = format!("{skill}/SKILL.md for shell write of {path}.");
        assert!(tree.contains(&named), "{tree}");
    }
    let attached = write("just write -- cp --target-directory=docs x");
    assert!(attached.contains("for opaque shell write"), "{attached}");
}

#[test]
fn vac_check_entry_reminds_state_once_per_context() {
    let (_temp, root) = project();
    let commit = "just run write -- git commit -q -m done";
    let first = hook(&root, "exec_command", json!({"cmd": commit}));
    let (decision, message) = answer(&first);
    assert_eq!(decision, "deny");
    let state = "- Required: read and apply {root}/.agents/skills/edit-state/SKILL.md for opaque shell write; VAC check entry. Source: hooks.routes[6], hooks.routes[7].";
    let state = state.replace("{root}", &root.display().to_string());
    assert!(message.contains(&state), "{message}");
    assert!(message.contains("- Guidance: read and apply"), "{message}");
    assert_eq!(hook(&root, "Bash", json!({"command": commit})), Value::Null);
    assert_eq!(
        hook(&root, "Bash", json!({"command": "just check"})),
        Value::Null
    );
    let write = hook(
        &root,
        "Bash",
        json!({"command": "just run write -- touch ok"}),
    );
    assert_eq!(write, Value::Null);
}

// DECISION: D213
#[test]
fn corrupt_or_unavailable_route_state_stops_like_an_unapplied_requirement() {
    let (_temp, root) = project();
    let source = "Project/agent_hooks/mod.rs";
    let decision = |path: &str| answer(&edit(&root, path)).0.to_owned();
    assert_eq!(decision(source), "deny");
    assert_eq!(edit(&root, source), Value::Null);
    let reminders = root.join(".cache/runtime/reminders");
    for entry in fs::read_dir(&reminders).unwrap() {
        let path = entry.unwrap().path();
        let state = path
            .extension()
            .is_some_and(|extension| extension == "json");
        if state {
            fs::write(&path, "corrupt").unwrap();
        }
    }
    assert_eq!(decision(source), "deny");
    fs::rename(&reminders, root.join(".cache/moved")).unwrap();
    fs::write(&reminders, "occupied").unwrap();
    for _ in 0..2 {
        let stopped = edit(&root, source);
        let (decision, message) = answer(&stopped);
        assert_eq!(decision, "deny", "{message}");
        assert!(message.contains("state unavailable"), "{message}");
    }
    assert_eq!(decision("notes.txt"), "allow");
}
