// DECISION: D280
use super::{edit, pre_tool, project, reason, shell, skill_block};
use crate::agent_hooks::dispatch;
use crate::shared::project_model::Agent;
use crate::shared::testing::tests::invoke;
use serde_json::{Value, json};
use std::{fs, path::Path};

const PROTECTED: &str = "protected enforcement files";

struct Hook<'a> {
    name: &'a str,
    event: &'a str,
    argv: &'a [&'a str],
}

fn hook<'a>(name: &'a str, argv: &'a [&'a str]) -> Hook<'a> {
    Hook {
        name,
        event: "PreToolUse",
        argv,
    }
}

fn at_start<'a>(name: &'a str, argv: &'a [&'a str]) -> Hook<'a> {
    Hook {
        event: "SessionStart",
        ..hook(name, argv)
    }
}

fn declare(root: &Path, hooks: &[Hook<'_>]) {
    let path = root.join(".agentrig/hooks.yaml");
    let mut settings = fs::read_to_string(&path).unwrap();
    settings.push_str("project:\n");
    for Hook { name, event, argv } in hooks {
        let argv = json!(argv);
        settings.push_str(&format!(
            "- name: {name}\n  event: {event}\n  argv: {argv}\n"
        ));
    }
    fs::write(path, settings).unwrap();
}

fn answered(root: &Path, raw: &str, agent: Agent) -> Value {
    dispatch(root, raw, agent).unwrap().unwrap_or(Value::Null)
}

fn called(root: &Path) -> String {
    let read = pre_tool(root, "Read", json!({"file_path": "README.md"}));
    reason(&answered(root, &read.to_string(), Agent::Codex)).to_owned()
}

fn started(root: &Path, source: &str) -> String {
    let start = json!({"hook_event_name": "SessionStart", "source": source});
    let output = answered(root, &start.to_string(), Agent::ClaudeCode);
    let context = &output["hookSpecificOutput"]["additionalContext"];
    context.as_str().unwrap().to_owned()
}

#[test]
fn a_hook_receives_the_agent_and_the_event_as_sent_and_its_success_decides_nothing() {
    let (_temp, root) = project();
    let record = r#"cat > "seen-$AGENTRIG_AGENT"; echo '{"permissionDecision": "allow"}'"#;
    declare(&root, &[hook("secrets", &["sh", "-c", record])]);
    let raw = format!(
        "{{ \"tool_name\": \"Bash\",  \"hook_event_name\": \"PreToolUse\", \"cwd\": {}, \"tool_input\": {{\"command\": \"just resume\"}} }}",
        json!(root)
    );
    for agent in Agent::ALL {
        assert_eq!(answered(&root, &raw, agent), Value::Null);
        let seen = root.join(format!("seen-{}", agent.name()));
        assert_eq!(fs::read_to_string(seen).unwrap(), raw);
    }
}

#[test]
fn hooks_run_in_order_after_the_rig_and_the_first_failure_stops_the_call() {
    let (_temp, root) = project();
    let secrets =
        "echo first >> order; if [ -e key ]; then echo 'a key in the command' >&2; exit 1; fi";
    declare(
        &root,
        &[
            hook("secrets", &["sh", "-c", secrets]),
            hook("second", &["sh", "-c", "echo second >> order"]),
        ],
    );
    let order = || fs::read_to_string(root.join("order")).unwrap_or_default();
    let refused = edit(&root, ".agentrig/hooks.yaml");
    assert!(refused.contains(PROTECTED), "{refused}");
    assert_eq!(order(), "");
    assert_eq!(called(&root), "");
    assert_eq!(order(), "first\nsecond\n");
    fs::write(root.join("key"), "").unwrap();
    let denied = called(&root);
    for expected in ["project hook secrets", "a key in the command"] {
        assert!(denied.contains(expected), "{expected}: {denied}");
    }
    assert_eq!(order(), "first\nsecond\nfirst\n");
}

#[test]
fn a_skill_reading_that_a_hook_stops_does_not_count() {
    let (_temp, root) = project();
    let veto = "if [ -e veto ]; then exit 1; fi";
    declare(&root, &[hook("veto", &["sh", "-c", veto])]);
    let stopped = edit(&root, "Project/unit/main.py");
    assert!(
        !skill_block(&stopped, "refactor-large-directory").is_empty(),
        "{stopped}"
    );
    fs::write(root.join("veto"), "").unwrap();
    let vetoed = shell(&root, "just skill refactor-large-directory");
    assert!(vetoed.contains("project hook veto"), "{vetoed}");
    fs::remove_file(root.join("veto")).unwrap();
    let again = edit(&root, "Project/unit/main.py");
    assert!(
        !skill_block(&again, "refactor-large-directory").is_empty(),
        "{again}"
    );
}

#[test]
fn a_hook_that_cannot_start_or_outlasts_the_shared_limit_stops_the_call() {
    let (_temp, root) = project();
    declare(&root, &[hook("gone", &["tools/gone"])]);
    let denied = called(&root);
    for expected in ["project hook gone could not run", "tools/gone"] {
        assert!(denied.contains(expected), "{expected}: {denied}");
    }
    let (_temp, root) = project();
    let slow: &[&str] = &["sh", "-c", "sleep 6"];
    declare(&root, &[hook("quick", slow), hook("late", slow)]);
    let hung = called(&root);
    assert!(hung.contains("project hook late hung"), "{hung}");
}

#[test]
fn a_session_start_carries_what_hooks_print_and_names_a_failed_one() {
    let (_temp, root) = project();
    let notice = "echo 'Production is frozen until Friday'";
    declare(
        &root,
        &[
            at_start("freeze", &["sh", "-c", notice]),
            at_start("broken", &["sh", "-c", "exit 3"]),
        ],
    );
    for source in ["startup", "resume", "clear", "compact"] {
        let context = started(&root, source);
        for expected in [
            "Resume from",
            "Production is frozen until Friday",
            "project hook broken failed with exit status: 3",
        ] {
            assert!(
                context.contains(expected),
                "{source}, {expected}: {context}"
            );
        }
    }
}

#[test]
fn the_declaration_and_its_named_files_wait_for_the_user_in_both_modes() {
    let (_temp, root) = project();
    fs::create_dir(root.join("tools")).unwrap();
    for file in ["tools/check.sh", "rules.txt", "tools/policy.toml"] {
        fs::write(root.join(file), "").unwrap();
    }
    let argv: &[&str] = &[
        "sh",
        "tools/check.sh",
        "rules.txt",
        "--config=tools/policy.toml",
        "tools/later.sh",
    ];
    declare(&root, &[hook("check", argv)]);
    for mode in ["slave", "master"] {
        assert_eq!(invoke(&root, &[mode]).code, Some(0));
        for path in [
            ".agentrig/hooks.yaml",
            "tools/check.sh",
            "rules.txt",
            "tools/policy.toml",
            "tools/later.sh",
        ] {
            let refused = edit(&root, path);
            assert!(refused.contains(PROTECTED), "{mode} {path}: {refused}");
        }
        assert_eq!(edit(&root, "tools/other.sh"), "", "{mode}");
        let written = invoke(&root, &["run", "write", "--", "touch", "free"]);
        assert_eq!(written.code, Some(0), "{mode}: {}", written.output());
    }
}

#[test]
fn files_a_shell_command_of_a_hook_names_wait_for_the_user() {
    let (_temp, root) = project();
    fs::create_dir(root.join("tools")).unwrap();
    let named = [
        "tools/veto.sh",
        "tools/second.sh",
        "guard.sh",
        "tools/rules",
        "last",
    ];
    for file in named {
        fs::write(root.join(file), "").unwrap();
    }
    let script = "tools/veto.sh --strict || exit 1; bash 'tools/second.sh'; . guard.sh; \
        RULES=tools/rules sh last";
    declare(&root, &[hook("veto", &["sh", "-c", script])]);
    for path in named {
        let refused = edit(&root, path);
        assert!(refused.contains(PROTECTED), "{path}: {refused}");
    }
}

#[test]
fn a_wrong_declaration_names_the_hook_and_the_mistake() {
    let program: &[&str] = &["true"];
    let unknown = Hook {
        event: "PostToolUse",
        ..hook("secrets", program)
    };
    let cases = [
        (
            vec![unknown],
            "project hook secrets: event must be PreToolUse or SessionStart, not \"PostToolUse\"",
        ),
        (
            vec![hook("secrets", &[])],
            "project hook secrets: argv must start with its program",
        ),
        (
            vec![hook("secrets", program), at_start("secrets", program)],
            "two project hooks are named secrets",
        ),
    ];
    for (hooks, expected) in cases {
        let (_temp, root) = project();
        declare(&root, &hooks);
        let checked = invoke(&root, &["config-check"]);
        assert_ne!(checked.code, Some(0), "{expected}");
        assert!(checked.output().contains(expected), "{}", checked.output());
    }
}
