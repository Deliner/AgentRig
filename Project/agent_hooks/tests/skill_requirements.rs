// DECISION: D047
// DECISION: D247
use super::{hook, pre_tool, project, read_skill, respond, skill_block};
use crate::agent_hooks::dispatch;
use crate::shared::project_model::Agent;
use crate::shared::testing::tests::configure;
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
fn a_blocking_route_stops_until_its_skill_is_read_in_this_context() {
    let (_temp, root) = project();
    let source = "Project/unit/main.py";
    let first = edit(&root, source);
    let (decision, message) = answer(&first);
    assert_eq!(decision, "deny");
    for expected in [
        "stopped this Edit call before it ran",
        "Required for edit of Project/unit/main.py. Source: hooks.routes[0].",
        "refactor-large-directory/SKILL.md.",
        "Do: run `just skill refactor-large-directory`",
    ] {
        assert!(message.contains(expected), "{expected}: {message}");
    }
    let file = ".agentrig/skills/refactor-large-directory/SKILL.md";
    hook(&root, "Read", json!({"file_path": file}));
    hook(
        &root,
        "Bash",
        json!({"command": format!("just read -- cat {file}")}),
    );
    read_skill(&root, "refactor-large-director");
    assert_eq!(answer(&edit(&root, source)).0, "deny");
    read_skill(&root, "refactor-large-directory");
    assert_eq!(answer(&edit(&root, source)).0, "allow");
    assert_eq!(answer(&edit(&root, "Project/other/module.py")).0, "allow");
    let compact = json!({"hook_event_name": "SessionStart", "source": "compact"});
    dispatch(&root, &compact.to_string(), Agent::Codex).unwrap();
    assert_eq!(answer(&edit(&root, source)).0, "deny");
}

#[test]
fn a_reading_counts_only_for_the_session_and_agent_that_ran_it() {
    let (_temp, root) = project();
    let event = |tool: &str, input: Value, session: &str, agent: Option<&str>| {
        let mut event = pre_tool(&root, tool, input);
        event["session_id"] = json!(session);
        if let Some(agent) = agent {
            event["agent_id"] = json!(agent);
        }
        respond(&root, &event)
    };
    let reading = json!({"command": "just skill refactor-large-directory"});
    let source = json!({"file_path": "Project/unit/main.py"});
    assert_eq!(event("Bash", reading.clone(), "first", None), Value::Null);
    let other = event("Edit", source.clone(), "second", None);
    assert_eq!(answer(&other).0, "deny");
    let subagent = event("Edit", source.clone(), "first", Some("helper"));
    assert_eq!(answer(&subagent).0, "deny");
    let passes = |output: Value| assert_eq!(answer(&output).0, "allow", "{output}");
    passes(event("Edit", source.clone(), "first", None));
    assert_eq!(event("Bash", reading, "first", Some("helper")), Value::Null);
    passes(event("Edit", source, "first", Some("helper")));
}

const WHY: &str = "Why: you work under the rules of the rig.";

fn described(root: &Path, skill: &str) -> String {
    let file = root.join(format!(".agentrig/skills/{skill}/SKILL.md"));
    let source = fs::read_to_string(file).unwrap();
    let line = source
        .lines()
        .find_map(|line| line.strip_prefix("description: "))
        .unwrap();
    format!("Skill {skill}: {line}")
}

fn in_order(message: &str, parts: &[&str]) {
    let positions: Vec<_> = parts.iter().map(|part| message.find(part)).collect();
    assert!(
        positions.iter().all(Option::is_some),
        "{parts:?}: {message}"
    );
    assert!(positions.is_sorted(), "{parts:?}: {message}");
}

// DECISION: D248
#[test]
fn a_stop_says_what_it_stopped_why_which_skills_and_what_to_do() {
    let (_temp, root) = project();
    let output = edit(&root, "Ledger/Decisions/001.md");
    let message = answer(&output).1;
    let decisions = described(&root, "edit-decisions");
    let choice = described(&root, "norm-or-choice");
    in_order(
        message,
        &[
            "stopped this Edit call before it ran: edit of Ledger/Decisions/001.md.",
            WHY,
            &decisions,
            &choice,
            "This is absolute: the call does not run until you have read each required skill",
            "Do: run `just skill edit-decisions` and `just skill norm-or-choice`",
        ],
    );
    assert_eq!(message.matches(WHY).count(), 1, "{message}");
    assert_eq!(message.matches("This is absolute").count(), 1, "{message}");
}

#[test]
fn a_hint_a_protected_refusal_and_the_session_start_explain_themselves() {
    let (_temp, root) = project();
    let hint = edit(&root, "Ledger/Plan/RIG-7.md");
    let plan = described(&root, "edit-plan");
    let ahead = "The action goes ahead, but the rig requires doing this work by the skill";
    let hinted = [
        "AgentRig suggests a skill for this Edit call.",
        WHY,
        &plan,
        ahead,
        "Do: run `just skill edit-plan`",
    ];
    in_order(answer(&hint).1, &hinted);
    let protected = edit(&root, ".agentrig/hooks.yaml");
    let proposal = described(&root, "propose-protected-change");
    let refused = [
        "protected enforcement files .agentrig/hooks.yaml",
        WHY,
        &proposal,
        "the change does not run even after the reading",
        "Do: run `just skill propose-protected-change`",
    ];
    in_order(answer(&protected).1, &refused);
    let start = json!({"hook_event_name": "SessionStart", "source": "startup"});
    let started = respond(&root, &start);
    let introduced = [
        WHY,
        "Skill complexity-discipline: Use when designing or modifying non-trivial code",
        ahead,
        "Do: run `just skill complexity-discipline`",
    ];
    in_order(answer(&started).1, &introduced);
}

#[test]
fn a_route_without_block_hints_until_its_skill_is_read() {
    let (_temp, root) = project();
    read_skill(&root, "edit-plan");
    assert_eq!(edit(&root, "Ledger/Plan/RIG-7.md"), Value::Null);
    let hinted = edit(&root, "Ledger/Backlog/RIG-8.md");
    assert_eq!(answer(&hinted).0, "allow");
    assert_eq!(edit(&root, "Ledger/Backlog/RIG-9.md"), Value::Null);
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
        let first = dispatch(&root, &event.to_string(), agent).unwrap().unwrap();
        let (decision, message) = answer(&first);
        assert_eq!(decision, "deny", "{agent:?}");
        let skill = root.join(agent.skills()).join("norm-or-choice/SKILL.md");
        assert!(skill.is_file(), "{}", skill.display());
        let required = format!(
            "Required for edit of Ledger/Decisions/001.md. Source: hooks.routes[8].\n  File: {}.",
            skill.display()
        );
        assert!(message.contains(&required), "{agent:?}: {message}");
        let again = dispatch(&root, &event.to_string(), agent).unwrap().unwrap();
        assert_eq!(answer(&again).0, "deny", "{agent:?}");
        let reading = pre_tool(
            &root,
            "Bash",
            json!({"command": "just skill norm-or-choice"}),
        );
        assert_eq!(
            dispatch(&root, &reading.to_string(), agent).unwrap(),
            None,
            "{agent:?}"
        );
        assert_eq!(
            dispatch(&root, &event.to_string(), agent).unwrap(),
            None,
            "{agent:?}"
        );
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
    dispatch(&root, &start.to_string(), Agent::Codex).unwrap();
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
    let output = dispatch(&root, &event.to_string(), Agent::Codex)
        .unwrap()
        .unwrap();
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
    let architecture = "Required for edit of Project/a/y.rs; edit of Project/a/z.rs; edit of Project/b/x.rs. Source: hooks.routes[0].\n  File: ROOT/.agents/skills/refactor-large-directory/SKILL.md.";
    let plan = "Guidance for edit of Ledger/Plan/RIG-7.md; edit of Ledger/Archive/RIG-6.md. Source: hooks.routes[1], hooks.routes[2].\n  File: ROOT/.agents/skills/edit-plan/SKILL.md.";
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

// DECISION: D254
#[test]
fn a_catalog_command_that_declares_no_write_names_no_skill() {
    let (_temp, root) = project();
    for command in [
        "just run read -- rm Ledger/Plan/001.md",
        "just run write -- git add x",
        "just run write -- sh -c true",
    ] {
        let response = hook(&root, "Bash", json!({"command": command}));
        assert_eq!(response, Value::Null, "{command}");
    }
}

// DECISION: D254
#[test]
fn a_command_that_declares_writes_names_their_skills_before_it_runs() {
    let (_temp, root) = project();
    route(
        &root,
        "- include: [numbers/**]\n  skill: .agentrig/skills/refactor-large-directory/SKILL.md\n  events: [shell]\n  block: true\n",
    );
    configure(
        &root,
        "commands",
        "number: {purpose: Number a card, argv: ['true'], writes: [numbers/next, Ledger/Plan]}",
    );
    let run = json!({"command": "just run number"});
    let first = hook(&root, "Bash", run.clone());
    let (decision, message) = answer(&first);
    assert_eq!(decision, "deny", "{message}");
    let blocking = skill_block(message, "refactor-large-directory");
    assert!(
        blocking.contains("shell write of numbers/next"),
        "{message}"
    );
    let hinted = skill_block(message, "edit-plan");
    assert!(hinted.contains("shell write of Ledger/Plan"), "{message}");
    read_skill(&root, "refactor-large-directory");
    assert_eq!(hook(&root, "Bash", run), Value::Null);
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
    let named = "for shell write of Ledger/Plan/001.md.";
    assert!(skill_block(&plan, "edit-plan").contains(named), "{plan}");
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
        let named = format!("for shell write of {path}.");
        assert!(skill_block(&tree, skill).contains(&named), "{tree}");
    }
    assert_eq!(write("just write -- cp --target-directory=docs x"), "");
}

// DECISION: D275
#[test]
fn an_unbalanced_quote_inside_an_argument_refuses_nothing_by_itself() {
    let (_temp, root) = project();
    let search = r#"just run read -- rg -F '"call_id":"exec-'"#;
    assert_eq!(hook(&root, "Bash", json!({"command": search})), Value::Null);
    let commits = [
        r#"just run write -- git commit -q -m "this repository's commands""#,
        r#"just run write -- sh -c "git commit -m done""#,
        r#"just run write -- sh -c "git commit -m done # it's""#,
        r#"just run write -- sh -c "echo; 'git' commit -m 'x""#,
    ];
    for commit in commits {
        let response = hook(&root, "Bash", json!({"command": commit}));
        let (decision, message) = answer(&response);
        assert_eq!(decision, "deny", "{commit}: {message}");
        let stated = skill_block(message, "edit-state");
        assert!(stated.contains("VAC check entry"), "{commit}: {message}");
        assert!(!message.contains("closing quote"), "{commit}: {message}");
    }
    read_skill(&root, "edit-state");
    for commit in commits {
        let response = hook(&root, "Bash", json!({"command": commit}));
        assert_eq!(response, Value::Null, "{commit}");
    }
}

#[test]
fn vac_check_entry_stops_until_state_is_read() {
    let (_temp, root) = project();
    let commit = "just run write -- git commit -q -m done";
    let first = hook(&root, "exec_command", json!({"cmd": commit}));
    let (decision, message) = answer(&first);
    assert_eq!(decision, "deny");
    let state = "Required for VAC check entry. Source: hooks.routes[7].";
    let stated = skill_block(message, "edit-state");
    assert!(stated.contains(state), "{message}");
    assert!(!message.contains("shell write"), "{message}");
    read_skill(&root, "edit-state");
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
    read_skill(&root, "refactor-large-directory");
    assert_eq!(edit(&root, source), Value::Null);
    let reminders = root.join(".cache/runtime/records/reminders");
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
