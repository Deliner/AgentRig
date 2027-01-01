mod agents;
mod layout;
mod rig;
mod rust_layout;
mod wizard;

use super::init;
use crate::system_access::fs_with_context::{Permissions, PermissionsExt};
use crate::tests::{git, invoke, repository, run, runtime, snapshot, write};
use anyhow::Result;
use serde_yaml_ng::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

// DECISION: D053
const WORKER_LOCAL_CHECKS: [&str; 8] = [
    "build",
    "candidate-lint",
    "rustfmt",
    "ruff-format",
    "ruff",
    "mypy",
    "typos",
    "vulture",
];

type Capabilities = BTreeMap<&'static str, BTreeSet<String>>;

fn yaml(path: &Path) -> Value {
    serde_yaml_ng::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn flow(text: &str) -> Value {
    serde_yaml_ng::from_str(text).unwrap()
}

fn consumer() -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    (temp, root)
}

fn initialize(root: &Path, args: &[&str]) -> Result<i32> {
    let args: Vec<String> = args.iter().copied().map(str::to_owned).collect();
    init(root, &args)
}

fn text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

fn names(entries: &Value, name: impl Fn(&Value) -> String) -> BTreeSet<String> {
    entries.as_sequence().unwrap().iter().map(name).collect()
}

fn skills(directory: &Path, found: &mut BTreeSet<String>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let skill = path.ends_with("SKILL.md");
        let nested = path.is_dir();
        if skill {
            found.insert(directory.file_name().unwrap().to_string_lossy().into());
        } else if nested {
            skills(&path, found);
        }
    }
}

fn check_capability(check: &Value) -> String {
    let command = check["kind"] == "command";
    let field = if command { "command" } else { "kind" };
    text(&check[field])
}

fn capabilities(service: &Path, skill_root: &Path, worker_local: &[&str]) -> Capabilities {
    let rules = &yaml(&service.join("lint.yaml"))["rules"];
    let routes = &yaml(&service.join("hooks.yaml"))["routes"];
    let checks = yaml(&service.join("checks.yaml"));
    let route_skill = |route: &Value| {
        let skill = text(&route["skill"]);
        skill.rsplit('/').nth(1).unwrap().to_owned()
    };
    let mut checks = names(&checks, check_capability);
    checks.retain(|check| !worker_local.contains(&check.as_str()));
    let mut skill_names = BTreeSet::new();
    skills(skill_root, &mut skill_names);
    BTreeMap::from([
        ("rule-kinds", names(rules, |rule| text(&rule["kind"]))),
        ("skills", skill_names),
        ("routes", names(routes, route_skill)),
        ("checks", checks),
    ])
}

fn divergences(delivered: &Capabilities, live: &Capabilities) -> Vec<String> {
    let mut report = Vec::new();
    for (dimension, shipped) in delivered {
        let present = &live[dimension];
        let only_delivered: Vec<_> = shipped.difference(present).collect();
        let only_live: Vec<_> = present.difference(shipped).collect();
        let delivered_extra = !only_delivered.is_empty();
        if delivered_extra {
            report.push(format!(
                "{dimension} only in init delivery: {only_delivered:?}"
            ));
        }
        let live_extra = !only_live.is_empty();
        if live_extra {
            report.push(format!("{dimension} only in repository: {only_live:?}"));
        }
    }
    report
}

#[test]
fn init_collision_preserves_existing_files() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let path = root.join("justfile");
    fs::write(&path, "user contents").unwrap();
    let error = initialize(&root, &["--key", "RIG"])
        .unwrap_err()
        .to_string();
    assert!(error.contains("collision"), "{error}");
    let entries: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(entries, [path.clone()]);
    assert_eq!(fs::read_to_string(path).unwrap(), "user contents");
}

#[test]
fn init_refuses_an_existing_hook_registration_and_keeps_it() {
    let refusals = [
        (
            "custom-hooks",
            "setup conflict: core.hooksPath=custom-hooks; existing registration preserved",
        ),
        (
            ".agentrig/hooks",
            "existing VCS hook registration=.agentrig/hooks; init will not replace it",
        ),
    ];
    for (registered, refusal) in refusals {
        let (_temp, root) = consumer();
        git(&root, &["init", "-q"]);
        git(&root, &["config", "core.hooksPath", registered]);
        let error = initialize(&root, &["--key", "RIG"])
            .unwrap_err()
            .to_string();
        assert_eq!(error, refusal);
        assert_eq!(git(&root, &["config", "core.hooksPath"]), registered);
        assert!(!root.join(".agentrig").exists(), "{registered}");
    }
}

fn refused(root: &Path) -> String {
    let before = snapshot(root);
    let refused = initialize(root, &["--key", "RIG"]).unwrap_err();
    assert_eq!(snapshot(root), before);
    refused.to_string()
}

#[test]
fn init_refuses_to_disable_the_hooks_git_already_runs() {
    let (_temp, root) = consumer();
    git(&root, &["init", "-q"]);
    let hook = root.join(".git/hooks/pre-push");
    write(&root, ".git/hooks/pre-push", "#!/bin/sh\nexit 0\n");
    fs::set_permissions(&hook, Permissions::from_mode(0o755)).unwrap();
    let refusal = refused(&root);
    assert!(refusal.contains(hook.to_str().unwrap()), "{refusal}");
    assert!(!refusal.contains(".sample"), "{refusal}");
    fs::set_permissions(&hook, Permissions::from_mode(0o644)).unwrap();
    assert_eq!(initialize(&root, &["--key", "RIG"]).unwrap(), 0);
}

#[test]
fn init_refuses_ignore_rules_that_keep_the_runtime_out_of_git() {
    for versioned in [true, false] {
        let (_temp, root) = consumer();
        if versioned {
            git(&root, &["init", "-q"]);
        }
        write(&root, ".gitignore", "target/\nbin/\n");
        let refusal = refused(&root);
        for named in [".agentrig/bin/agentrig by bin/", ".gitignore:2"] {
            assert!(refusal.contains(named), "{named}: {refusal}");
        }
    }
}

#[test]
fn init_refuses_an_ignore_file_that_git_would_not_keep() {
    let (_temp, root) = consumer();
    git(&root, &["init", "-q"]);
    write(&root, ".git/info/exclude", "/.gitignore\n");
    let refusal = refused(&root);
    let named = refusal.contains(".gitignore by /.gitignore");
    assert!(named, "{refusal}");
}

#[test]
fn init_refuses_an_ignore_file_behind_a_link_that_git_does_not_read() {
    let (_temp, root) = consumer();
    write(&root, "shared/ignore", "target/\n");
    symlink("shared/ignore", root.join(".gitignore")).unwrap();
    let refusal = refused(&root);
    let named = refusal.contains(".gitignore is a symbolic link");
    assert!(named, "{refusal}");
}

#[test]
fn init_installs_nothing_when_it_cannot_write_the_ignore_file() {
    let (_temp, root) = consumer();
    write(&root, ".gitignore", "target/\n");
    let read_only = Permissions::from_mode(0o444);
    fs::set_permissions(root.join(".gitignore"), read_only).unwrap();
    let refusal = refused(&root);
    assert!(refusal.contains(".gitignore"), "{refusal}");
}

// INVARIANT: I050
#[test]
fn init_hides_the_temporary_files_of_cards_and_keeps_the_rules_of_the_ignore_file() {
    let cases: [(Option<&[u8]>, &[u8]); 7] = [
        (None, b".tmp/\n"),
        (Some(b"target/\n"), b"target/\n.tmp/\n"),
        (Some(b"target/"), b"target/\n.tmp/\n"),
        (Some(b"# .tmp/\n/.tmp/\n"), b"# .tmp/\n/.tmp/\n.tmp/\n"),
        (Some(b"# \xea\xfd\xf8\n"), b"# \xea\xfd\xf8\n.tmp/\n"),
        (Some(b".tmp/\ntarget/\n"), b".tmp/\ntarget/\n"),
        (Some(b".tmp/"), b".tmp/"),
    ];
    for (existing, expected) in cases {
        let (_temp, root) = consumer();
        let file = root.join(".gitignore");
        if let Some(existing) = existing {
            fs::write(&file, existing).unwrap();
        }
        assert_eq!(initialize(&root, &["--key", "RIG"]).unwrap(), 0);
        let case = existing.map(String::from_utf8_lossy);
        assert_eq!(fs::read(&file).unwrap(), expected, "{case:?}");
    }
}

#[test]
fn init_marks_the_include_entries_that_select_nothing_yet() {
    let marks = |root: &Path| {
        let marked = |module: &str, entries: fn(&Value) -> &Value| {
            let settings = yaml(&root.join(".agentrig").join(module));
            let entries = entries(&settings).as_sequence().unwrap();
            let marks = entries
                .iter()
                .filter_map(|entry| Some((text(&entry["id"]), entry.get("empty")?.clone())));
            marks.collect::<BTreeMap<_, _>>()
        };
        let checks = marked("checks.yaml", |settings| settings);
        (checks, marked("lint.yaml", |settings| &settings["rules"]))
    };
    let (_temp, blank) = consumer();
    write(&blank, ".tmp/trial/README.md", "# Trial\n");
    write(&blank, ".tmp/trial/probe.py", "value = 1\n");
    assert_eq!(initialize(&blank, &["--key", "RIG"]).unwrap(), 0);
    let (checks, rules) = marks(&blank);
    let waiting = BTreeMap::from([("tests".to_owned(), flow("[Project/**]"))]);
    assert_eq!(checks, waiting);
    assert_eq!(rules["architecture"], flow("[Project, Project/**]"));
    let checked = invoke(&blank, &["config-check"]);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
    let (_temp, started) = consumer();
    write(&started, "Project/unit/main.py", "value = 1\n");
    assert_eq!(initialize(&started, &["--key", "RIG"]).unwrap(), 0);
    let (checks, rules) = marks(&started);
    assert_eq!(checks, BTreeMap::new());
    assert!(!rules.contains_key("architecture"), "{rules:?}");
}

fn assert_config_describes(files: &[(&str, &str)], state: &[&[&str]]) {
    let (_temp, root) = consumer();
    for (path, contents) in files {
        write(&root, path, contents);
    }
    for arguments in state {
        git(&root, arguments);
    }
    assert_eq!(initialize(&root, &["--key", "RIG"]).unwrap(), 0);
    let checked = invoke(&root, &["config-check"]);
    let output = checked.output();
    assert_eq!(checked.code, Some(0), "{files:?} {state:?}: {output}");
}

#[test]
fn init_describes_the_files_that_git_sees_once_temporary_files_are_hidden() {
    let states: [&[&[&str]]; 3] = [
        &[],
        &[&["init", "-q"]],
        &[&["init", "-q"], &["add", "--all"]],
    ];
    for path in [
        ".tmp/README.md",
        "docs/.tmp/README.md",
        ".TMP/README.md",
        "Project/.tmp/probe.py",
    ] {
        for state in states {
            assert_config_describes(&[(path, "value = 1\n")], state);
        }
    }
}

#[test]
fn init_describes_the_files_that_the_ignore_files_of_the_project_leave_to_git() {
    let trees = [
        [("docs/.gitignore", "!*\n"), ("docs/.tmp/README.md", "")],
        [(".gitignore", "!.tmp/\n"), (".tmp/README.md", "")],
        [(".gitignore", ".tmp/\n!.tmp/\n"), (".tmp/README.md", "")],
        [(".gitignore", "venv/\n"), ("venv/README.md", "")],
        [("Project/data/.gitignore", "*\n"), ("Project/main.py", "")],
        [(".gitignore", "note.txt\n"), (":!note.txt", "")],
        [(".gitignore", "e\u{301}/\n"), ("e\u{301}/README.md", "")],
        [(".gitignore", "\u{e9}/\n"), ("e\u{301}/README.md", "")],
    ];
    for files in trees {
        assert_config_describes(&files, &[]);
        assert_config_describes(&files, &[&["init", "-q"]]);
    }
}

#[test]
fn init_describes_the_files_that_the_repository_of_the_project_shows() {
    assert_config_describes(
        &[(".gitignore", "Build/\n"), ("build/README.md", "")],
        &[&["init", "-q"], &["config", "core.ignoreCase", "false"]],
    );
    assert_config_describes(
        &[(".TMP/README.md", "")],
        &[&["init", "-q"], &["config", "core.ignoreCase", "false"]],
    );
    assert_config_describes(
        &[("rules/.gitignore", "!.tmp/\n"), (".tmp/README.md", "")],
        &[
            &["init", "-q"],
            &["config", "core.excludesFile", "rules/.gitignore"],
        ],
    );
    let commit = ["commit", "-q", "--allow-empty", "-m", "Start"];
    let identity = [
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
    ];
    for library in ["Project/vendor/library", "Project/.tmp"] {
        assert_config_describes(
            &[(".gitignore", "vendor/\n"), ("Project/vendor/note.txt", "")],
            &[
                &["init", "-q"],
                &["init", "-q", library],
                &[&["-C", library][..], &identity, &commit].concat(),
                &["add", "--force", library],
            ],
        );
    }
}

#[test]
fn init_leaves_the_files_of_a_nested_repository_to_it() {
    let library = "Project/library";
    let files = [
        ("Project/library/README.md", ""),
        ("Project/library/main.py", "value = 1\n"),
    ];
    assert_config_describes(&files, &[&["init", "-q", library]]);
    assert_config_describes(&files, &[&["init", "-q"], &["init", "-q", library]]);
}

#[test]
fn init_accepts_a_project_with_a_path_near_the_limit_of_the_system() {
    const LONGEST: usize = 1020;
    let (_temp, root) = consumer();
    write(&root, ".gitignore", "node_modules/\n");
    let mut deepest = root.join("node_modules");
    while deepest.as_os_str().len() + 1 < LONGEST {
        let rest = LONGEST - 1 - deepest.as_os_str().len();
        deepest.push("d".repeat(rest.min(100)));
    }
    fs::create_dir_all(&deepest).unwrap();
    assert_eq!(initialize(&root, &["--key", "RIG"]).unwrap(), 0);
}

#[test]
fn init_reads_a_linked_ignore_file_no_more_than_git_does() {
    let (_temp, root) = consumer();
    write(&root, "docs/README.md", "");
    write(&root, "rules", "README.md\n");
    symlink("../rules", root.join("docs/.gitignore")).unwrap();
    assert_eq!(initialize(&root, &["--key", "RIG"]).unwrap(), 0);
    let checked = invoke(&root, &["config-check"]);
    assert_eq!(checked.code, Some(0), "{}", checked.output());
}

#[test]
fn init_applies_the_personal_git_rules_only_where_the_repository_does() {
    let (_home, home) = consumer();
    write(&home, "ignore", "README.md\n");
    write(&home, "template/info/exclude", "README.md\n");
    let personal = format!(
        "[user]\nname = Rig\nemail = rig@example.invalid\n\
         [core]\nexcludesFile = {home}/ignore\n[init]\ntemplateDir = {home}/template\n",
        home = home.display()
    );
    write(&home, "config", &personal);
    let own_rules: &[&[&str]] = &[
        &["init", "-q"],
        &["config", "core.excludesFile", "/dev/null"],
    ];
    for state in [own_rules, &[]] {
        let (_temp, root) = consumer();
        write(&root, "README.md", "");
        for arguments in state {
            git(&root, arguments);
        }
        for arguments in [&["init", "--key", "RIG"][..], &["config-check"]] {
            let mut command = runtime(&root, arguments);
            let result = run(command.env("GIT_CONFIG_GLOBAL", home.join("config")), "");
            let output = result.output();
            assert_eq!(result.code, Some(0), "{state:?} {arguments:?}: {output}");
        }
    }
}

#[test]
fn python_init_tests_code_outside_the_source_directory() {
    let layouts = [
        (
            "Project/unit.py",
            "[Project/**]",
            "[python3, -m, pytest, Project]",
        ),
        ("unit/main.py", "['**']", "[python3, -m, pytest]"),
    ];
    for (path, include, argv) in layouts {
        let (_temp, root) = consumer();
        write(&root, path, "value = 1\n");
        assert_eq!(initialize(&root, &["--key", "RIG"]).unwrap(), 0);
        let checks = yaml(&root.join(".agentrig/checks.yaml"));
        let mut checks = checks.as_sequence().unwrap().iter();
        let tests = checks.find(|check| check["id"] == "tests").unwrap();
        assert!(tests.get("empty").is_none(), "{tests:?}");
        let commands = yaml(&root.join(".agentrig/commands.yaml"));
        let found = (&tests["include"], &commands["test"]["argv"]);
        assert_eq!(found, (&flow(include), &flow(argv)), "{path}");
    }
}

// INVARIANT: I020
#[test]
fn init_delivers_the_universal_capabilities_of_this_repository() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let args = ["--key", "RIG", "--language", "python"];
    assert_eq!(initialize(&root, &args).unwrap(), 0);
    let service = root.join(".agentrig");
    let delivered = capabilities(&service, &service.join("skills"), &WORKER_LOCAL_CHECKS);
    let live_service = repository().join(".agentrig");
    let live_skills = repository().join("Project/project_setup/skills");
    let live = capabilities(&live_service, &live_skills, &WORKER_LOCAL_CHECKS);
    let report = divergences(&delivered, &live);
    assert!(report.is_empty(), "{report:?}");
    let exposed = capabilities(&live_service, &live_skills, &[]);
    let toolchain = divergences(&delivered, &exposed);
    let reported = toolchain.iter().any(|message| message.contains("build"));
    assert!(reported, "{toolchain:?}");
    for dimension in ["rule-kinds", "skills", "routes"] {
        let mut one_sided = live.clone();
        one_sided.get_mut(dimension).unwrap().insert("demo".into());
        let report = divergences(&delivered, &one_sided);
        let named = |message: &String| message.contains(dimension) && message.contains("demo");
        assert!(report.iter().any(named), "{report:?}");
    }
}
