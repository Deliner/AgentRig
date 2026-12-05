// DECISION: D246
use super::{DECISION, committed, installed, read, start};
use crate::shared::testing::tests::{configure, edit_yaml, git, invoke, synchronize};
use serde_json::{Value, json};
use std::{fs, path::Path};

type Edit = fn(&mut Value);

const LINT: &str = ".agentrig/lint.yaml";
const UNAPPROVED: &str = "has not approved";
const GONE: &str = "gone/**";
const PROJECT: &str = ".agentrig/project.yaml";
const CHECKS: &str = ".agentrig/checks.yaml";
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

fn approved(root: &Path) {
    let approved = invoke(root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    let accepted = committed(root, "approved");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
}

// DECISION: D261
#[test]
fn in_master_a_new_lint_exception_commits_only_with_the_users_approval() {
    let (_temp, root) = installed();
    start(&root, "excepting");
    switched(&root, "master");
    excepted(&root);
    let refused = committed(&root, "exception");
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    assert!(
        refused.stderr.contains("probe.yaml:1"),
        "{}",
        refused.stderr
    );
    approved(&root);
}

// DECISION: D261
#[test]
fn in_master_moving_or_disabling_the_lint_setting_commits_only_with_the_users_approval() {
    let (_temp, root) = installed();
    start(&root, "repointing");
    switched(&root, "master");
    fs::copy(root.join(LINT), root.join("other-lint.yaml")).unwrap();
    let repointings: [fn(&Path); 2] = [
        |root| {
            edit_yaml(&root.join(PROJECT), |project: &mut Value| {
                project["paths"]["lint"] = json!("other-lint.yaml");
            });
        },
        |root| {
            edit_yaml(&root.join(CHECKS), |checks: &mut Value| {
                let all = checks.as_array_mut().unwrap();
                all.retain(|check| check["id"] != "lint");
            });
            edit_yaml(&root.join(PROJECT), |project: &mut Value| {
                project["capabilities"]["lint"] = json!(false);
            });
        },
    ];
    for repoint in repointings {
        repoint(&root);
        let refused = committed(&root, "repointed");
        assert_eq!(refused.code, Some(1), "{}", refused.output());
        for named in [PROJECT, UNAPPROVED] {
            assert!(refused.stderr.contains(named), "{}", refused.stderr);
        }
        git(&root, &["reset", "-q", "--hard"]);
    }
    git(&root, &["rm", "-q", "--cached", PROJECT]);
    unhooked(&root, "unrecorded");
    let installed = read(&root, PROJECT);
    fs::write(root.join(PROJECT), format!("{installed}\n")).unwrap();
    let refused = committed(&root, "recorded");
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    assert!(refused.stderr.contains(UNAPPROVED), "{}", refused.stderr);
    approved(&root);
}

// DECISION: D261
#[test]
fn in_both_modes_lint_settings_tighten_freely_and_weaken_only_with_the_users_approval() {
    let (_temp, root) = installed();
    settled(&root);
    start(&root, "settings");
    for mode in ["slave", "master"] {
        switched(&root, mode);
        for (index, weaken) in weakenings().into_iter().enumerate() {
            edit_yaml(&root.join(LINT), weaken);
            let refused = committed(&root, "weakened");
            let output = refused.output();
            assert_eq!(refused.code, Some(1), "{mode} weakening {index}: {output}");
            for named in [LINT, UNAPPROVED] {
                assert!(refused.stderr.contains(named), "{mode} {index}: {output}");
            }
            git(&root, &["reset", "-q", "--hard", "trunk"]);
        }
        for (index, tighten) in tightenings().into_iter().enumerate() {
            edit_yaml(&root.join(LINT), tighten);
            let accepted = committed(&root, "tightened");
            let output = accepted.output();
            assert_eq!(
                accepted.code,
                Some(0),
                "{mode} tightening {index}: {output}"
            );
            git(&root, &["reset", "-q", "--hard", "trunk"]);
        }
    }
    for (mode, weaken) in ["slave", "master"].into_iter().zip(weakenings()) {
        switched(&root, mode);
        edit_yaml(&root.join(LINT), weaken);
        approved(&root);
        git(&root, &["reset", "-q", "--hard", "trunk"]);
    }
}

fn listed(value: &mut Value) -> &mut Vec<Value> {
    value.as_array_mut().unwrap()
}

fn rules(lint: &mut Value) -> &mut Vec<Value> {
    lint["rules"].as_array_mut().unwrap()
}

fn rule<'a>(lint: &'a mut Value, id: &str) -> &'a mut Value {
    rules(lint)
        .iter_mut()
        .find(|rule| rule["id"] == id)
        .unwrap()
}

fn settled(root: &Path) {
    edit_yaml(&root.join(LINT), |lint: &mut Value| {
        listed(&mut lint["exclude"]).push(json!(GONE));
        let size = rule(lint, "file-size");
        listed(&mut size["exclude"]).push(json!(GONE));
        size["overrides"] = json!([
            {"include": ["docs/**"], "warning": 1000, "error": 2000},
            {"include": ["tight/**"], "warning": 5, "error": 10},
        ]);
        let skill = size["error_skill"].clone();
        rules(lint).push(json!({"id": "layout", "kind": "directory-architecture",
            "target": "directory", "include": ["nowhere/**"], "extensions": [".rs"],
            "level": "error", "warning_skill": skill, "error_skill": skill,
            "architecture": {"fan_out": 5, "disallowed": [{"path": "std::fs",
                "reason": "owned", "replacement": "owner", "allow": ["a/**", "b/**"]}]}}));
    });
    git(root, &["add", "."]);
    unhooked(root, "settled");
}

fn unhooked(root: &Path, message: &str) {
    let silenced = ["-c", "core.hooksPath=/dev/null"];
    git(root, &[&silenced[..], &["commit", "-qm", message]].concat());
}

fn weakenings() -> [Edit; 12] {
    [
        |lint| rules(lint).retain(|rule| rule["id"] != "file-size"),
        |lint| rule(lint, "file-size")["enabled"] = json!(false),
        |lint| rule(lint, "file-size")["error"] = json!(100_000),
        |lint| rule(lint, "file-size")["exclude"] = json!(["**"]),
        |lint| {
            lint["exclude"]
                .as_array_mut()
                .unwrap()
                .push(json!("src/**"))
        },
        |lint| rule(lint, "file-size")["include"] = json!(["src/**"]),
        |lint| rule(lint, "file-size")["overrides"][0]["error"] = json!(3000),
        |lint| rule(lint, "file-size")["overrides"] = json!([]),
        |lint| rule(lint, "layout")["level"] = json!("warning"),
        |lint| rule(lint, "layout")["architecture"]["fan_out"] = json!(6),
        |lint| rule(lint, "layout")["architecture"]["disallowed"] = json!([]),
        |lint| {
            let layout = rule(lint, "layout");
            let allow = &mut layout["architecture"]["disallowed"][0]["allow"];
            allow.as_array_mut().unwrap().push(json!("c/**"));
        },
    ]
}

fn tightenings() -> [Edit; 8] {
    [
        |lint| listed(&mut lint["exclude"]).retain(|path| path != GONE),
        |lint| {
            let excluded = &mut rule(lint, "file-size")["exclude"];
            listed(excluded).retain(|path| path != GONE);
        },
        |lint| {
            let mut added = rule(lint, "file-size").clone();
            added["id"] = json!("added-file-size");
            rules(lint).insert(0, added);
        },
        |lint| rule(lint, "file-size")["error"] = json!(450),
        |lint| rule(lint, "file-size")["overrides"][0]["error"] = json!(1500),
        |lint| {
            let overrides = &mut rule(lint, "file-size")["overrides"];
            overrides.as_array_mut().unwrap().remove(0);
        },
        |lint| rule(lint, "layout")["architecture"]["fan_out"] = json!(4),
        |lint| {
            let layout = rule(lint, "layout");
            layout["architecture"]["disallowed"][0]["allow"] = json!(["a/**"]);
        },
    ]
}

#[test]
fn in_master_protected_changes_commit_without_approval_except_the_kept_files() {
    let (_temp, root) = installed();
    start(&root, "modes");
    switched(&root, "master");
    configure(
        &root,
        "commands",
        "extra:\n  purpose: Run more\n  argv: [sh, -c, 'true']\n",
    );
    synchronize(&root);
    let changed = committed(&root, "commands");
    assert_eq!(changed.code, Some(0), "{}", changed.output());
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
    synchronize(&root);
    let refused = committed(&root, "slave");
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    for path in [COMMANDS, ".agentrig/just/project.just"] {
        assert!(refused.stderr.contains(path), "{path}: {}", refused.stderr);
    }
}
