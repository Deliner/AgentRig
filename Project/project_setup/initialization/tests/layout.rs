use super::{consumer, flow, initialize, yaml};
use crate::system_access::fs_with_context::{Permissions, PermissionsExt};
use crate::tests::{Run, git, hermetic, initialized, invoke, launch, run, snapshot, worker, write};
use std::{collections::BTreeSet, fs, path::Path};

const MODULES: [&str; 8] = [
    "project.yaml",
    "git.yaml",
    "commands.yaml",
    "checks.yaml",
    "hooks.yaml",
    "oracles.yaml",
    "tools.yaml",
    "rust.yaml",
];
const SERVICE: &str = "rig space's $cash";
const WATCHING_GIT: &str = r#"#!/bin/sh
[ "$1" = --exec-path ] && exit 1
ls -A "$PROJECT" >> "$SEEN"
PATH="$REAL" exec git "$@"
"#;
const SESSION: &str = r#"{"hook_event_name": "SessionStart", "session_id": "custom-service"}"#;
const INVALID_LAYOUTS: [(Option<&str>, &[&str]); 13] = [
    (Some(".codex"), &[]),
    (Some(".claude"), &[]),
    (None, &["--skills", ".agentrig/bin/agentrig"]),
    (None, &["--skills", ".agents/skills"]),
    (None, &["--skills", ".claude"]),
    (None, &["--skills", ".tmp/skills"]),
    (None, &["--service", ".tmp/rig"]),
    (None, &["--service", "tools/.tmp/rig"]),
    (None, &["--service", ".TMP/rig"]),
    (None, &["--service", ".cache/rig"]),
    (None, &["--service", ".CACHE/rig"]),
    (None, &["--service", ".gitignore"]),
    (None, &["--skills", ".GITIGNORE/skills"]),
];
const AGENT_SKILLS: [&str; 2] = [".agents/skills", ".claude/skills"];

fn refused(root: &Path, args: &[&str]) {
    let before = snapshot(root);
    assert!(initialize(root, args).is_err(), "{args:?}");
    assert_eq!(snapshot(root), before, "{args:?}");
}

fn adapters(root: &Path, service: &Path) {
    let installed = service.join("bin/agentrig");
    let doctor = run(&mut launch(&installed, root, &["doctor"]), "");
    assert_eq!(doctor.code, Some(0), "{}", doctor.output());
    let checked = run(hermetic("just").arg("config-check").current_dir(root), "");
    assert_eq!(checked.code, Some(0), "{}", checked.output());
    let hooks = fs::read_to_string(root.join(".codex/hooks.json")).unwrap();
    let hooks: serde_json::Value = serde_json::from_str(&hooks).unwrap();
    let command = hooks["hooks"]["SessionStart"][0]["hooks"][0]["command"].as_str();
    let mut session = hermetic("sh");
    session.args(["-c", command.unwrap()]).current_dir(root);
    let started = run(&mut session, SESSION);
    assert_eq!(started.code, Some(0), "{}", started.output());
    assert!(started.stdout.contains("complexity"), "{}", started.stdout);
    let blocked = run(
        hermetic(service.join("hooks/pre-commit")).current_dir(root),
        "",
    );
    assert_ne!(blocked.code, Some(0));
    assert!(blocked.stderr.contains("feature"), "{}", blocked.stderr);
    assert!(root.join(".cache/runtime/records/reminders").is_dir());
}

// INVARIANT: I022
#[test]
fn init_always_keeps_memory_in_ledger_and_sources_in_project() {
    let (_temp, root) = consumer();
    for option in ["--source", "--memory"] {
        refused(&root, &["--key", "RIG", option, "Other"]);
    }
    let result = invoke(&root, &["init", "--key", "RIG"]);
    assert_eq!(result.code, Some(0), "{}", result.output());
    assert!(
        !result.stdout.contains("lint-baseline"),
        "{}",
        result.stdout
    );
    let paths = &yaml(&root.join(".agentrig/project.yaml"))["paths"];
    let layout = (&paths["memory"], &paths["sources"]);
    assert_eq!(layout, (&flow("Ledger"), &flow("[Project/**]")));
    assert!(root.join("Ledger/State.md").is_file());
}

#[test]
fn init_refuses_a_project_it_already_installed_and_changes_nothing() {
    let (_temp, root) = initialized();
    refused(&root, &["--key", "RIG"]);
}

#[test]
fn init_writes_the_queue_key_it_is_given_and_refuses_none_or_another_before_writing() {
    let (_temp, root) = consumer();
    refused(&root, &[]);
    refused(&root, &["--key", "rig-1"]);
    assert_eq!(initialize(&root, &["--key", "RIG"]).unwrap(), 0);
    let key = &yaml(&root.join(".agentrig/project.yaml"))["key"];
    assert_eq!(key, &flow("RIG"));
}

fn declared(base: &Path, root: &Path, args: &[&str]) -> Run {
    let mut command = hermetic(worker());
    command.args(["init", "--root"]).arg(root).args(args);
    run(command.current_dir(base), "")
}

// DECISION: D282
#[test]
fn init_creates_a_missing_root_only_when_it_accepts_the_key() {
    let (_temp, base) = consumer();
    let root = base.join("missing/consumer");
    let refusals: [(&[&str], &str); 2] = [
        (&[], "init needs --key KEY"),
        (&["--key", "rig-1"], "is not a key"),
    ];
    for (args, reason) in refusals {
        let refused = declared(&base, &root, args);
        assert_eq!(refused.code, Some(2), "{args:?}: {}", refused.output());
        assert!(refused.stderr.contains(reason), "{}", refused.stderr);
        assert!(!base.join("missing").exists(), "{args:?}");
    }
    let accepted = declared(&base, &root, &["--key", "RIG"]);
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    assert!(root.join(".agentrig/project.yaml").is_file());
}

// DECISION: D282
#[test]
fn init_creates_backlog_plan_and_archive_without_card_indexes() {
    let (_temp, root) = consumer();
    assert_eq!(initialize(&root, &["--key", "RIG"]).unwrap(), 0);
    let memory = root.join("Ledger");
    for directory in ["Drafts", "Backlog", "Plan", "Archive"] {
        assert!(memory.join(directory).is_dir(), "{directory}");
    }
    for index in ["Backlog.md", "Plan.md"] {
        assert!(!memory.join(index).exists(), "{index}");
    }
}

// DECISION: D188
#[test]
fn init_links_each_agent_skill_directory_to_the_installed_skills() {
    let (_temp, root) = consumer();
    assert_eq!(initialize(&root, &["--key", "RIG"]).unwrap(), 0);
    let installed = fs::read_to_string(root.join(".agentrig/skills/repair/SKILL.md")).unwrap();
    for directory in AGENT_SKILLS {
        let target = fs::read_link(root.join(directory)).unwrap();
        assert_eq!(target, Path::new("../.agentrig/skills"), "{directory}");
        let seen = fs::read_to_string(root.join(directory).join("repair/SKILL.md")).unwrap();
        assert_eq!(seen, installed, "{directory}");
    }
}

// DECISION: D190
#[test]
fn init_starts_a_repository_without_commits_on_its_base_with_an_empty_commit() {
    for existing in [None, Some("trunk")] {
        let (_temp, root) = consumer();
        if let Some(branch) = existing {
            git(&root, &["init", "-q", "-b", branch]);
            fs::write(root.join("notes.txt"), "staged\n").unwrap();
            git(&root, &["add", "notes.txt"]);
        }
        let args = ["--key", "RIG", "--base", "main"];
        assert_eq!(initialize(&root, &args).unwrap(), 0);
        assert_eq!(git(&root, &["symbolic-ref", "HEAD"]), "refs/heads/main");
        let subjects = git(&root, &["log", "--format=%s", "main"]);
        assert_eq!(subjects, "Start the repository", "{existing:?}");
        let tree = git(&root, &["ls-tree", "-r", "--name-only", "main"]);
        assert_eq!(tree, "", "{existing:?}");
        let staged = git(&root, &["diff", "--cached", "--name-only"]);
        let expected = existing.map_or("", |_| "notes.txt");
        assert_eq!(staged, expected, "{existing:?}");
    }
}

#[test]
fn init_names_lint_errors_in_existing_files_without_a_way_to_accept_them() {
    let (_temp, root) = consumer();
    fs::write(root.join("README.md"), format!("{}\n", "x".repeat(130))).unwrap();
    let result = invoke(&root, &["init", "--key", "RIG"]);
    assert_eq!(result.code, Some(0), "{}", result.output());
    let named =
        "Lint errors in existing files: 1. The gate refuses a commit while lint reports an error;";
    assert!(result.stdout.contains(named), "{}", result.stdout);
    let recipes = fs::read_to_string(root.join(".agentrig/just/lint.just")).unwrap();
    assert!(!recipes.contains("lint-baseline"), "{recipes}");
    let help = invoke(&root, &["--help"]);
    assert!(!help.stdout.contains("lint-baseline"), "{}", help.stdout);
    let removed = invoke(&root, &["lint-baseline"]);
    let unknown = "unknown command \"lint-baseline\"";
    assert!(removed.stderr.contains(unknown), "{}", removed.output());
    assert_eq!(invoke(&root, &["lint"]).code, Some(1));
}

// DECISION: D246
#[test]
fn init_offers_the_mode_recipes_and_no_consent() {
    let (_temp, root) = consumer();
    let result = invoke(&root, &["init", "--key", "RIG"]);
    assert_eq!(result.code, Some(0), "{}", result.output());
    let modes = fs::read_to_string(root.join(".agentrig/just/mode.just")).unwrap();
    for recipe in ["master:", "slave:"] {
        assert!(modes.contains(recipe), "{modes}");
    }
    let delivery = fs::read_to_string(root.join(".agentrig/just/delivery.just")).unwrap();
    assert!(!delivery.contains("consent"), "{delivery}");
    for removed in ["consent", "revoke-consent", "consented-pins"] {
        let refused = invoke(&root, &[removed]);
        let unknown = format!("unknown command \"{removed}\"");
        assert!(refused.stderr.contains(&unknown), "{}", refused.output());
    }
}

#[test]
fn init_rejects_invalid_layout_before_writing() {
    for (existing, args) in INVALID_LAYOUTS {
        let (_temp, root) = consumer();
        if let Some(name) = existing {
            fs::write(root.join(name), "user data").unwrap();
        }
        refused(&root, &[&["--key", "RIG"][..], args].concat());
    }
}

#[test]
fn init_refuses_a_path_that_makes_the_instructions_too_wide_or_too_long_for_lint() {
    let (_temp, root) = consumer();
    let wide = [104, 120].map(|length| "s".repeat(length));
    let long = ["rig dir"; 80].join("/");
    let refusals: [&[&str]; 3] = [
        &["--service", &wide[0]],
        &["--skills", &wide[1]],
        &["--language", "rust", "--service", &long],
    ];
    for options in refusals {
        let args = [&["--key", "RIG"][..], options].concat();
        refused(&root, &args);
        let reason = initialize(&root, &args).unwrap_err().to_string();
        assert!(reason.contains("AGENTS.md"), "{reason}");
    }
    let fitting = "я".repeat(103);
    let args = ["--key", "RIG", "--service", &fitting];
    assert_eq!(initialize(&root, &args).unwrap(), 0);
    let linted = invoke(&root, &["lint"]);
    assert_eq!(linted.code, Some(0), "{}", linted.output());
}

#[test]
fn init_keeps_out_of_the_project_until_it_installs() {
    let (_temp, base) = consumer();
    write(&base, "bin/git", WATCHING_GIT);
    fs::set_permissions(base.join("bin/git"), Permissions::from_mode(0o755)).unwrap();
    let states: [(&str, &[&str]); 2] = [
        ("plain", &[".gitignore", "docs"]),
        ("versioned", &[".git", ".gitignore", "docs"]),
    ];
    for (name, own) in states {
        let root = base.join(name);
        write(&root, "docs/README.md", "");
        write(&root, ".gitignore", "bin/\n");
        let versioned = own.contains(&".git");
        if versioned {
            git(&root, &["init", "-q"]);
        }
        let mut command = launch(worker(), &root, &["init", "--key", "RIG"]);
        let mut settings = command.get_envs();
        let real = settings.find_map(|(key, value)| value.filter(|_| key == "PATH"));
        let real = real.unwrap().to_owned();
        let mut watched = base.join("bin").into_os_string();
        watched.push(":");
        watched.push(&real);
        let seen = base.join(format!("{name}.txt"));
        command
            .env("PATH", &watched)
            .env("REAL", real)
            .env("PROJECT", &root)
            .env("SEEN", &seen);
        let refused = run(&mut command, "");
        assert!(refused.stderr.contains("by bin/"), "{}", refused.output());
        let seen = fs::read_to_string(seen).unwrap();
        let seen: BTreeSet<&str> = seen.lines().collect();
        assert_eq!(seen, own.iter().copied().collect(), "{name}");
    }
}

fn custom_service(language: &str) {
    let (_temp, root) = consumer();
    git(&root, &["init", "-q"]);
    let args = [
        "init",
        "--key",
        "RIG",
        "--language",
        language,
        "--service",
        SERVICE,
    ];
    let result = invoke(&root, &args);
    assert_eq!(result.code, Some(0), "{}", result.output());
    let entries = fs::read_dir(root.join(".agentrig")).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let expected = MODULES.into_iter().chain(["just"]).map(str::to_owned);
    assert_eq!(names.collect::<BTreeSet<_>>(), expected.collect());
    assert!(!root.join(".worker").exists());
    adapters(&root, &root.join(SERVICE));
}

// DECISION: D039
#[test]
fn custom_python_service_executes_installed_adapters() {
    custom_service("python");
}

// DECISION: D039
#[test]
fn custom_rust_service_executes_installed_adapters() {
    custom_service("rust");
}

#[test]
fn invalid_service_leaves_consumer_untouched() {
    for service in ["../escape", "bad\npath", "{{injection}}"] {
        let (_temp, root) = consumer();
        refused(&root, &["--key", "RIG", "--service", service]);
    }
}
