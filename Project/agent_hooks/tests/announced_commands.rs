// DECISION: D269
use super::respond;
use crate::shared::testing::tests::{configure, initialized, invoke};
use serde_json::{Value, json};
use std::{fs, path::Path};

const DELIVERED_WHOLE: usize = 10_000;

fn declare(root: &Path, name: &str, settings: Value) {
    let command = json!({ name: settings });
    configure(root, "commands", &command.to_string());
}

fn marked(purpose: &str) -> Value {
    json!({"purpose": purpose, "argv": ["true"], "announce": "context"})
}

fn started(root: &Path, source: &str) -> String {
    let start = json!({"hook_event_name": "SessionStart", "source": source});
    let answer = respond(root, &start);
    let context = answer["hookSpecificOutput"]["additionalContext"].as_str();
    context.unwrap_or_else(|| panic!("{answer}")).to_owned()
}

#[test]
fn every_context_window_receives_the_rig_commands_and_the_marked_project_commands() {
    let (_temp, root) = initialized();
    declare(&root, "install-note9", marked("Install on the phone"));
    declare(
        &root,
        "unmarked",
        json!({"purpose": "Stay unlisted", "argv": ["true"]}),
    );
    for source in ["startup", "clear", "compact"] {
        let context = started(&root, source);
        let expected = [
            "- `just list`: List the rig and project commands with their purposes",
            "- `just read -- PROGRAM ARGS`: Run any program to inspect files",
            "- `just approve`: Approve proposed changes; only the user runs it",
            "- `just job-cleanup ARGS`: Remove finished runs",
            "- `just install-note9`: Install on the phone",
        ];
        for line in expected {
            assert!(context.contains(line), "{source}: {line}: {context}");
        }
        assert!(!context.contains("unmarked"), "{source}: {context}");
    }
    let commands = root.join(".agentrig/commands.yaml");
    let declared = fs::read_to_string(&commands).unwrap();
    let renamed = declared.replace("Install on the phone", "Install on the tablet");
    fs::write(commands, renamed).unwrap();
    let context = started(&root, "startup");
    assert!(context.contains("Install on the tablet"), "{context}");
}

#[test]
fn configuration_accepts_sixteen_marked_commands_and_refuses_what_cannot_be_listed() {
    let (_temp, root) = initialized();
    for number in 1..=16 {
        declare(&root, &format!("marked-{number}"), marked("p"));
    }
    let accepted = invoke(&root, &["config-check"]);
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    let context = started(&root, "startup");
    for number in 1..=16 {
        let line = format!("- `just marked-{number}`: p");
        assert!(context.contains(&line), "{line}: {context}");
    }
    let length = context.chars().count();
    assert!(length < DELIVERED_WHOLE, "{length}: {context}");
    declare(&root, "marked-17", marked("p"));
    let refused = invoke(&root, &["config-check"]);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    for named in ["at most 16", "marked-1, ", "marked-17"] {
        assert!(
            refused.output().contains(named),
            "{named}: {}",
            refused.output()
        );
    }
}

#[test]
fn configuration_refuses_to_mark_a_rig_command_or_one_without_a_purpose() {
    for (name, settings, reason) in [
        ("check", marked("p"), "the rig puts its own commands"),
        ("silent", marked(""), "needs a purpose"),
    ] {
        let (_temp, root) = initialized();
        declare(&root, name, settings);
        let refused = invoke(&root, &["config-check"]);
        assert_ne!(refused.code, Some(0), "{name}: {}", refused.output());
        assert!(
            refused.output().contains(reason),
            "{name}: {}",
            refused.output()
        );
    }
}

#[test]
fn an_initialized_agent_guide_does_not_repeat_the_command_list() {
    let (_temp, root) = initialized();
    for guide in ["AGENTS.md", "CLAUDE.md"] {
        let text = fs::read_to_string(root.join(guide)).unwrap();
        for purpose in [
            "Remove finished runs",
            "Show the measured edges of a directory",
        ] {
            assert!(!text.contains(purpose), "{guide}: {text}");
        }
    }
}
