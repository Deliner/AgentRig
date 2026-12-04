// DECISION: D249
// DECISION: D019
// DECISION: D006
use super::{initialized, respond};
use crate::agent_hooks::dispatch;
use crate::shared::calling_agent::Agent;
use crate::shared::testing::{FAIL, GATE, project};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const SCHEDULE: [(u64, Option<&str>); 10] = [
    (99, None),
    (100, Some("REASSESS_CURRENT_WORK")),
    (100, None),
    (200, Some("REASSESS_CURRENT_WORK")),
    (201, None),
    (300, Some("FULL_REFRESH_REQUIRED")),
    (301, None),
    (50, None),
    (149, None),
    (150, Some("REASSESS_CURRENT_WORK")),
];
const CONTEXT_RESET: usize = 7;
const FULL_REFRESH: &str = "FULL_REFRESH_REQUIRED";
const UNAVAILABLE: &str = "Hook session state unavailable";

fn skill(agent: Agent, name: &str) -> String {
    format!("{}/{name}/SKILL.md", agent.skills())
}

fn answer(root: &Path, event: &Value, agent: Agent) -> Value {
    dispatch(root, event, agent).unwrap().unwrap_or(Value::Null)
}

fn session() -> (TempDir, PathBuf) {
    let (temp, root) = initialized(&["--skills", "guides"]);
    for (name, before, after) in [
        (
            "project",
            "runtime: .cache/runtime",
            "runtime: .scratch/state",
        ),
        (
            "hooks",
            "reminder: guides/complexity-discipline/context-reminder.json",
            "reminder: .scratch/reminder.json",
        ),
    ] {
        let path = root.join(format!(".agentrig/{name}.yaml"));
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text.replace(before, after)).unwrap();
    }
    let scratch = root.join(".scratch");
    fs::create_dir(&scratch).unwrap();
    let settings = json!({"attention_interval_tokens": 100, "full_refresh_interval_tokens": 300,
        "attention_message": "REASSESS_CURRENT_WORK"});
    fs::write(scratch.join("reminder.json"), settings.to_string()).unwrap();
    fs::write(scratch.join("transcript.jsonl"), "").unwrap();
    (temp, root)
}

fn common(root: &Path) -> Value {
    let transcript = root.join(".scratch/transcript.jsonl");
    json!({"cwd": root, "session_id": "portable", "transcript_path": transcript})
}

fn merged(common: &Value, fields: Value) -> Value {
    let mut event = common.clone();
    let fields = fields.as_object().unwrap().clone();
    event.as_object_mut().unwrap().extend(fields);
    event
}

fn writing(common: &Value, path: &str) -> Value {
    let fields = json!({"hook_event_name": "PreToolUse", "tool_name": "Write",
        "tool_input": {"file_path": path}});
    merged(common, fields)
}

fn usage(count: u64, agent: Agent) -> Value {
    match agent {
        Agent::ClaudeCode => json!({"type": "assistant", "message": {"usage": {
            "input_tokens": count / 2, "cache_creation_input_tokens": count / 4,
            "cache_read_input_tokens": count - count / 2 - count / 4, "output_tokens": 10000}}}),
        Agent::Codex => json!({"type": "event_msg", "payload": {"type": "token_count",
            "info": {"last_token_usage": {"input_tokens": count}}}}),
    }
}

fn append(transcript: &Path, text: &str) {
    let mut file = OpenOptions::new().append(true).open(transcript).unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

fn saved(directory: &Path) -> Value {
    let entries = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path());
    let mut states = entries.filter(|path| path.extension().is_some_and(|kind| kind == "json"));
    serde_json::from_str(&fs::read_to_string(states.next().unwrap()).unwrap()).unwrap()
}

fn reminded(output: &Value, expected: Option<&str>) {
    let specific = &output["hookSpecificOutput"];
    match expected {
        None => assert!(specific.get("permissionDecision").is_none(), "{output}"),
        Some(text) => {
            assert_eq!(specific["permissionDecision"], "deny", "{output}");
            let reason = specific["permissionDecisionReason"].as_str().unwrap();
            assert!(reason.contains(text), "{text}: {reason}");
        }
    }
}

fn said(agent: Agent, message: &str, text: &str, call: &str) -> Value {
    match agent {
        Agent::ClaudeCode => json!({"type": "assistant", "message": {"id": message, "content": [
            {"type": "text", "text": text}, {"type": "tool_use", "id": call}]}}),
        Agent::Codex => json!({"type": "response_item", "payload": {"type": "message",
            "role": "assistant", "id": message,
            "content": [{"type": "output_text", "text": text}]}}),
    }
}

fn say(root: &Path, agent: Agent, message: &str, text: &str) {
    let transcript = root.join(".scratch/transcript.jsonl");
    append(
        &transcript,
        &format!("{}\n", said(agent, message, text, message)),
    );
}

fn read_discipline(root: &Path, agent: Agent) {
    let fields = json!({"hook_event_name": "PreToolUse", "tool_name": "Bash",
        "tool_use_id": "reading", "tool_input": {"command": "just skill complexity-discipline"}});
    let output = answer(root, &merged(&common(root), fields), agent);
    assert_eq!(output, Value::Null);
}

fn reassess(root: &Path, expected: &str, agent: Agent) {
    let full = expected == FULL_REFRESH;
    if full {
        read_discipline(root, agent);
    }
    say(root, agent, expected, "Reassessed: the current approach");
}

fn follow_schedule(root: &Path, edit: &Value, agent: Agent) {
    let transcript = root.join(".scratch/transcript.jsonl");
    let mut owed = None;
    for (index, (count, expected)) in SCHEDULE.into_iter().enumerate() {
        if let Some(stop) = std::mem::replace(&mut owed, expected) {
            reassess(root, stop, agent);
        }
        append(&transcript, &format!("{}\n", usage(count, agent)));
        let output = answer(root, edit, agent);
        reminded(&output, expected);
        let delivered = [0, CONTEXT_RESET].contains(&index);
        let guided = output.to_string().contains(&skill(agent, "edit-state"));
        assert_eq!(guided, delivered, "{index}: {output}");
    }
    let size = fs::metadata(&transcript).unwrap().len();
    assert_eq!(
        saved(&root.join(".scratch/state/reminders"))["scan_offset"],
        size
    );
}

// DECISION: D243
// INVARIANT: I007
#[test]
fn portable_reminder_schedule_retry_and_compaction() {
    for agent in Agent::ALL {
        let (_temp, root) = session();
        let common = common(&root);
        let start = merged(&common, json!({"hook_event_name": "SessionStart"}));
        let started = answer(&root, &start, agent).to_string();
        let discipline = skill(agent, "complexity-discipline");
        for expected in [FULL_REFRESH, &discipline, "Ledger/State.md"] {
            assert!(started.contains(expected), "{expected}: {started}");
        }
        let edit = writing(&common, "Ledger/State.md");
        follow_schedule(&root, &edit, agent);
        let compact = merged(&start, json!({"source": "compact"}));
        let refreshed = answer(&root, &compact, agent).to_string();
        assert!(refreshed.contains(FULL_REFRESH), "{refreshed}");
        let state = saved(&root.join(".scratch/state/reminders"));
        assert_eq!(state["baseline_tokens"], 150);
        let output = answer(&root, &edit, agent);
        let decided = output["hookSpecificOutput"].get("permissionDecision");
        assert!(decided.is_none(), "{output}");
        let guided = output.to_string().contains(&skill(agent, "edit-state"));
        assert!(guided, "{output}");
        let memory = [
            ("Plan/RIG-7.md", "edit-plan"),
            ("Decisions.md", "edit-decisions"),
            ("Invariants.md", "edit-invariants"),
        ];
        for (file, name) in memory {
            let edit = writing(&common, &format!("Ledger/{file}"));
            let output = answer(&root, &edit, agent).to_string();
            let guidance = skill(agent, name);
            assert!(output.contains(&guidance), "{guidance}: {output}");
        }
    }
}

fn stopped(root: &Path, agent: Agent, tokens: u64) -> Value {
    let transcript = root.join(".scratch/transcript.jsonl");
    append(&transcript, &format!("{}\n", usage(tokens, agent)));
    let fields = json!({"tool_use_id": "stopped"});
    let edit = merged(&writing(&common(root), "src/example.rs"), fields);
    reminded(&answer(root, &edit, agent), Some(""));
    edit
}

fn held(root: &Path, edit: &Value, agent: Agent) {
    let output = answer(root, edit, agent);
    reminded(&output, Some("`Reassessed: <what you reassessed>`"));
}

fn passes(root: &Path, edit: &Value, agent: Agent) {
    reminded(&answer(root, edit, agent), None);
}

// DECISION: D249
#[test]
fn a_checkpoint_waits_for_a_reassessment_line_written_after_it() {
    for agent in Agent::ALL {
        let (_temp, root) = session();
        say(&root, agent, "early", "Reassessed: written before the stop");
        let edit = stopped(&root, agent, 100);
        held(&root, &edit, agent);
        say(&root, agent, "empty", "Reassessed:  ");
        held(&root, &edit, agent);
        say(&root, agent, "inside", "I wrote Reassessed: inside a line");
        held(&root, &edit, agent);
        say(&root, agent, "line", "Checked.\nReassessed: the scope");
        say(&root, agent, "later", "Retrying.");
        held(&root, &edit, agent);
        say(&root, agent, "again", "Checked.\nReassessed: the scope");
        passes(&root, &edit, agent);
        let next = stopped(&root, agent, 200);
        held(&root, &next, agent);
        say(&root, agent, "second", "Reassessed: the checks");
        passes(&root, &next, agent);
    }
}

#[test]
fn the_message_of_the_stopped_call_does_not_reassess() {
    let agent = Agent::ClaudeCode;
    let (_temp, root) = session();
    let edit = stopped(&root, agent, 100);
    let late = said(
        agent,
        "own",
        "Reassessed: written before the stop",
        "stopped",
    );
    append(
        &root.join(".scratch/transcript.jsonl"),
        &format!("{late}\n"),
    );
    held(&root, &edit, agent);
}

#[test]
fn a_full_refresh_needs_the_skill_read_before_the_line() {
    for agent in Agent::ALL {
        let (_temp, root) = session();
        read_discipline(&root, agent);
        let edit = stopped(&root, agent, 300);
        say(&root, agent, "only", "Reassessed: without the skill");
        let denied = answer(&root, &edit, agent);
        for expected in [
            FULL_REFRESH,
            "run `just skill complexity-discipline`",
            "This is absolute",
        ] {
            reminded(&denied, Some(expected));
        }
        read_discipline(&root, agent);
        held(&root, &edit, agent);
        say(&root, agent, "after", "Reassessed: by the whole skill");
        passes(&root, &edit, agent);
    }
}

#[test]
fn a_subagent_reassesses_in_its_own_record() {
    let agent = Agent::ClaudeCode;
    let (_temp, root) = session();
    let records = root.join(".scratch/transcript/subagents");
    fs::create_dir_all(&records).unwrap();
    let record = records.join("agent-helper.jsonl");
    fs::write(&record, "").unwrap();
    append(
        &root.join(".scratch/transcript.jsonl"),
        &format!("{}\n", usage(100, agent)),
    );
    let fields = json!({"agent_id": "helper", "tool_use_id": "stopped"});
    let edit = merged(&writing(&common(&root), "src/example.rs"), fields);
    reminded(&answer(&root, &edit, agent), Some(""));
    say(&root, agent, "main", "Reassessed: by the main agent");
    held(&root, &edit, agent);
    let line = said(agent, "own", "Reassessed: by the subagent", "other");
    append(&record, &format!("{line}\n"));
    passes(&root, &edit, agent);
}

#[test]
fn no_configured_discipline_does_not_invent_a_skill() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, FAIL, GATE);
    fs::write(root.join(".runtime"), "occupied").unwrap();
    let output = respond(&root, &json!({"hook_event_name": "SessionStart"})).to_string();
    assert!(output.contains("notes/State.md"), "{output}");
    for absent in [".agents/", FULL_REFRESH, UNAVAILABLE] {
        assert!(!output.contains(absent), "{absent}: {output}");
    }
}

#[test]
fn reminder_storage_failure_is_visible_and_recovers() {
    for path in ["src/example.rs", "Ledger/State.md"] {
        let (_temp, root) = session();
        let runtime = root.join(".scratch/state");
        fs::write(&runtime, "occupied").unwrap();
        let tokens = format!("{}\n", usage(300, Agent::Codex));
        append(&root.join(".scratch/transcript.jsonl"), &tokens);
        let fields = json!({"hook_event_name": "PreToolUse", "tool_name": "Edit",
            "tool_input": {"file_path": path}});
        let event = merged(&common(&root), fields);
        let output = respond(&root, &event);
        let specific = &output["hookSpecificOutput"];
        assert!(specific.get("permissionDecision").is_none(), "{output}");
        let context = specific["additionalContext"].as_str().unwrap();
        let reminders = runtime.join("reminders");
        for expected in [UNAVAILABLE, reminders.to_str().unwrap()] {
            assert!(context.contains(expected), "{expected}: {context}");
        }
        let guided = output
            .to_string()
            .contains(&skill(Agent::Codex, "edit-state"));
        assert_eq!(guided, path == "Ledger/State.md", "{path}: {output}");
        fs::remove_file(&runtime).unwrap();
        let recovered = respond(&root, &event).to_string();
        assert!(recovered.contains(FULL_REFRESH), "{recovered}");
        assert!(!recovered.contains(UNAVAILABLE), "{recovered}");
    }
}

fn held_until_reassessed(transcript: &Path, denied: &dyn Fn() -> bool) {
    assert!(denied());
    assert!(denied());
    let line = said(Agent::Codex, "line", "Reassessed: the edit", "line");
    append(transcript, &format!("{line}\n"));
    assert!(!denied());
}

#[test]
fn partial_and_truncated_transcripts_recover() {
    let (_temp, root) = initialized(&[]);
    let settings = r#"{"attention_interval_tokens": 100, "full_refresh_interval_tokens": 300}"#;
    fs::write(
        root.join(".agentrig/skills/complexity-discipline/context-reminder.json"),
        settings,
    )
    .unwrap();
    let transcript = root.join("transcript.jsonl");
    fs::write(&transcript, "").unwrap();
    let common = json!({"session_id": "partial", "transcript_path": transcript});
    respond(
        &root,
        &merged(&common, json!({"hook_event_name": "SessionStart"})),
    );
    let fields = json!({"hook_event_name": "PreToolUse", "tool_name": "Edit",
        "tool_input": {"path": "Ledger/State.md"}});
    let event = merged(&common, fields);
    let denied = || respond(&root, &event).to_string().contains("deny");
    let reminders = root.join(".cache/runtime/reminders");
    let record = usage(100, Agent::Codex).to_string();
    fs::write(&transcript, record.strip_suffix("}}").unwrap()).unwrap();
    assert!(!denied());
    assert_eq!(saved(&reminders)["scan_offset"], 0);
    fs::write(&transcript, format!("{record}\n")).unwrap();
    held_until_reassessed(&transcript, &denied);
    fs::write(&transcript, format!("{}\n", record.replace("100", "0"))).unwrap();
    assert!(!denied());
    let state = saved(&reminders);
    assert_eq!(
        state["scan_offset"],
        fs::metadata(&transcript).unwrap().len()
    );
    assert_eq!(state["latest_tokens"], 0);
    append(&transcript, &format!("invalid complete record\n{record}\n"));
    assert!(denied());
}
