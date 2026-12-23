use crate::shared::project_model::Context;
use crate::shared::project_model::VERSION;
use crate::shared::testing::tests::{FAIL, GATE, REPAIR, Run, invoke, project};
use std::os::unix::fs::symlink;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const READ: &str =
    "read:\n  argv: []\n  accepts_args: true\n  programs: {cat: {}, sh: {}}\n  access: read-only\n";
const INVALID: [(&str, &str, &str); 18] = [
    (
        "commands.yaml",
        "accepts_args: true",
        "accepts_args: options",
    ),
    ("commands.yaml", "sh: {}", "sh: {deny: [exec]}"),
    ("commands.yaml", "sh: {}", "sh: {deny: [--exec=x]}"),
    ("project.yaml", VERSION, "9.0.0"),
    ("project.yaml", "version: 1", "version: 7"),
    ("project.yaml", "memory: notes", "memory: ../outside"),
    ("project.yaml", "memory: notes", "memory: ./"),
    ("commands.yaml", "access: read-only", "access: readonly"),
    ("commands.yaml", "access: read-only", "access: true"),
    ("commands.yaml", "access: read-only", "read_only: true"),
    ("commands.yaml", "accepts_args: true", "accept_arg: true"),
    ("project.yaml", "skills: guides", "skills: /outside"),
    ("git.yaml", "base: trunk", "base: bad branch"),
    ("git.yaml", "base: trunk", "base: topic.lock"),
    ("git.yaml", "prefix: task/", "prefix: trunk"),
    ("git.yaml", "prefix: task/", "prefix: task//"),
    (
        "git.yaml",
        "prefix: task/",
        "prefix: task/\nremote: --mirror",
    ),
    ("project.yaml", "paths:", "lifetime: forever\npaths:"),
];
const STRICT: [&str; 3] = [
    "version: \"1\"",
    "version: 1\nversion: 1",
    "version: &schema 1",
];

fn configured(addition: &str, checks: &str) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    project(&root, &format!("{FAIL}{READ}"), checks);
    let identity = root.join(".agentrig/project.yaml");
    let text = fs::read_to_string(&identity).unwrap();
    fs::write(&identity, text + addition).unwrap();
    (temp, root)
}

fn change(root: &Path, module: &str, old: &str, new: &str) {
    let path = root.join(".agentrig").join(module);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(old), "{module}: {text}");
    fs::write(&path, text.replace(old, new)).unwrap();
}

fn rejected(root: &Path, case: &str) -> Run {
    let result = invoke(root, &["config-check"]);
    assert_eq!(result.code, Some(2), "{case}: {}", result.output());
    assert!(
        result.stderr.contains("ACTION:"),
        "{case}: {}",
        result.stderr
    );
    result
}

#[test]
fn disabled_lint_requires_consistent_gate() {
    let (_temp, root) = configured("capabilities:\n  lint: false\n", "[]\n");
    fs::remove_file(root.join("lint.yaml")).unwrap();
    let checked = invoke(&root, &["config-check"]);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
    let linted = invoke(&root, &["lint"]);
    assert_eq!(linted.code, Some(2), "{}", linted.output());
    let refused = linted.stderr.contains("capabilities.lint is disabled");
    assert!(refused, "{}", linted.stderr);
    let check = format!("- id: lint\n  kind: lint\n  skill: {REPAIR}\n");
    fs::write(root.join(".agentrig/checks.yaml"), check).unwrap();
    let configured = rejected(&root, "lint check");
    let named = configured.stderr.contains("lint check is configured");
    assert!(named, "{}", configured.stderr);
}

#[test]
fn unknown_capability_is_named() {
    for capability in ["unknown", "review", "delegation"] {
        let addition = format!("capabilities:\n  {capability}: true\n");
        let (_temp, root) = configured(&addition, GATE);
        let error = format!(
            "{:#}",
            crate::project_config::settings_load::load(&root)
                .err()
                .unwrap()
        );
        let named = error.contains(&format!("unknown field `{capability}`"));
        assert!(named, "{capability}: {error}");
    }
}

#[test]
fn root_yaml_is_strict() {
    for replacement in STRICT {
        let (_temp, root) = configured("", GATE);
        change(&root, "project.yaml", "version: 1", replacement);
        let result = rejected(&root, replacement);
        let (message, _) = result.stderr.split_once("ACTION:").unwrap();
        let named = message.contains(".agentrig/project.yaml");
        assert!(named, "{replacement}: {}", result.stderr);
    }
}

#[test]
fn configuration_errors_are_actionable() {
    let (_valid, root) = configured("", GATE);
    let accepted = invoke(&root, &["config-check"]);
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    for (module, old, new) in INVALID {
        let (_temp, root) = configured("", GATE);
        change(&root, module, old, new);
        rejected(&root, new);
    }
}

// DECISION: D038
#[test]
fn a_module_that_would_be_skipped_is_an_error_and_a_named_file_is_not() {
    let (_temp, root) = configured("", GATE);
    let modules = root.join(".agentrig");
    fs::copy(root.join("lint.yaml"), modules.join("rules.yaml")).unwrap();
    let unnamed = rejected(&root, "rules.yaml");
    let named = unnamed
        .stderr
        .contains(".agentrig/rules.yaml has no effect");
    assert!(named, "{}", unnamed.stderr);
    change(
        &root,
        "project.yaml",
        "lint: lint.yaml",
        "lint: .agentrig/rules.yaml",
    );
    let accepted = invoke(&root, &["config-check"]);
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    fs::rename(modules.join("checks.yaml"), modules.join("checks.yml")).unwrap();
    let misnamed = rejected(&root, "checks.yml");
    let named = misnamed
        .stderr
        .contains(".agentrig/checks.yml has no effect");
    assert!(named, "{}", misnamed.stderr);
    fs::remove_file(modules.join("checks.yml")).unwrap();
    symlink("absent.yaml", modules.join("checks.yaml")).unwrap();
    let dangling = rejected(&root, "dangling link");
    let named = dangling.stderr.contains(".agentrig/checks.yaml");
    assert!(named, "{}", dangling.stderr);
}

#[test]
fn a_pattern_among_the_protected_paths_is_an_error() {
    for pattern in ["tools/**", "tools/*.sh", "tools/{a,b}"] {
        let (_temp, root) = configured("", GATE);
        let hooks = format!("protected: ['{pattern}']\n");
        fs::write(root.join(".agentrig/hooks.yaml"), hooks).unwrap();
        let result = rejected(&root, pattern);
        let named = result.stderr.contains(&format!("{pattern} is a pattern"));
        assert!(named, "{pattern}: {}", result.stderr);
    }
}

// DECISION: D182
#[test]
fn rust_module_takes_only_a_list_of_compiler_flags() {
    for text in [
        "rustflags: --cap-lints allow\n",
        "rustflags: []\nflags: []\n",
        "rustflags: ['@flags.txt']\n",
        "rustflags: [\"--cfg\\x1f-Aunused\"]\n",
    ] {
        let (_temp, root) = configured("", GATE);
        fs::write(root.join(".agentrig/rust.yaml"), text).unwrap();
        let result = rejected(&root, text);
        let (message, _) = result.stderr.split_once("ACTION:").unwrap();
        let named = message.contains(".agentrig/rust.yaml");
        assert!(named, "{text}: {}", result.stderr);
    }
}

#[test]
fn project_key_takes_two_to_ten_uppercase_latin_letters() {
    for key in ["AB", "ABCDEFGHIJ"] {
        let (_temp, root) = configured("", GATE);
        let line = format!("key: {key}\n");
        change(&root, "project.yaml", "key: RIG\n", &line);
        let checked = invoke(&root, &["config-check"]);
        assert_eq!(checked.code, Some(0), "{key}: {}", checked.output());
    }
    for key in ["A", "ABCDEFGHIJK", "rig", "RIG1", "RIG-1", "RÏG", "''"] {
        let (_temp, root) = configured("", GATE);
        let line = format!("key: {key}\n");
        change(&root, "project.yaml", "key: RIG\n", &line);
        let result = rejected(&root, key);
        let named = result
            .stderr
            .contains("is not a key of 2 to 10 uppercase Latin letters");
        assert!(named, "{key}: {}", result.stderr);
    }
    let (_temp, root) = configured("", GATE);
    change(&root, "project.yaml", "key: RIG\n", "");
    let missing = rejected(&root, "no key");
    let named = missing.stderr.contains("missing field `key`");
    assert!(named, "{}", missing.stderr);
}

// DECISION: D038
#[test]
fn project_module_rejects_another_module_section() {
    let (_temp, root) = configured("commands: {}\n", GATE);
    let result = rejected(&root, "commands");
    let moved = result
        .stderr
        .contains("move commands to .agentrig/commands.yaml");
    assert!(moved, "{}", result.stderr);
}
