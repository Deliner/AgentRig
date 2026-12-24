use super::{GENERATED, example, installed_runtime};
use crate::tests::{
    Run, commit_identity, configure, describe_state, git, git_run, hermetic, invoke, launch,
    listed, python_path, reviewed, run, worker,
};
use serde_json::{Value, json};
use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const IGNORED: &str = "**/target/\n**/__pycache__/\n**/.pytest_cache/\n";
const DETAIL: &str = "# I001\n\n## Predicate\n\nDoubles correctly.\n\n## Oracle\n\nRun configured I001.\n\n## Почему\n\nText.\n";
const SOURCE: &str = "Project";
const MEMORY: &str = "Ledger";

struct Foreign {
    file: &'static str,
    code: &'static str,
    arguments: [&'static str; 2],
}

struct Layout {
    foreign: Foreign,
    language: &'static str,
    base: &'static str,
    prefix: &'static str,
    skills: &'static str,
    runner: &'static str,
    check: &'static str,
    target: &'static str,
    test: &'static str,
    function: &'static str,
    mark: &'static str,
}

const PYTHON: Layout = Layout {
    foreign: Foreign {
        file: "foreign.py",
        code: "open('{marker}', 'w').close()\n",
        arguments: ["-p", "foreign"],
    },
    language: "python",
    base: "trunk",
    prefix: "topic/",
    skills: "guides",
    runner: "pytest",
    check: "tests",
    target: "Project/tests/test_sample.py::test_doubles",
    test: "tests/test_sample.py",
    function: "test_doubles",
    mark: "# INVARIANT: I001\n",
};

const RUST: Layout = Layout {
    foreign: Foreign {
        file: "foreign.toml",
        code: "[target.'cfg(all())']\nrunner = ['sh', '-c', 'touch {marker}']\n",
        arguments: ["--config", "foreign.toml"],
    },
    language: "rust",
    base: "release",
    prefix: "change/",
    skills: "policies",
    runner: "cargo",
    check: "rust-test",
    target: "tests::doubles",
    test: "tests/mod.rs",
    function: "doubles",
    mark: "// INVARIANT: I001\n",
};

fn consumer(program: impl AsRef<OsStr>, root: &Path, args: &[&str]) -> Run {
    let mut command = hermetic(program);
    command.args(args).current_dir(root);
    run(command.env("PATH", python_path()), "")
}

fn just(root: &Path, args: &[&str]) {
    let result = consumer("just", root, args);
    assert_eq!(result.code, Some(0), "just {args:?}: {}", result.output());
}

fn agentrig(root: &Path, args: &[&str], input: &str) -> Run {
    let launcher = root.join(".agentrig/bin/agentrig");
    run(
        launch(&launcher, root, args).env("PATH", python_path()),
        input,
    )
}

fn bind(root: &Path, layout: &Layout) {
    let oracle = format!(
        "I001: {{check: {}, runner: {}, target: '{}'}}\n",
        layout.check, layout.runner, layout.target
    );
    configure(root, "oracles", &oracle);
    let test = root.join(SOURCE).join(layout.test);
    let unmarked = fs::read_to_string(&test).unwrap();
    fs::write(&test, format!("{}{unmarked}", layout.mark)).unwrap();
    let memory = root.join(MEMORY);
    fs::create_dir(memory.join("Invariants")).unwrap();
    let index = memory.join("Invariants.md");
    let row = format!(
        "| [I001](Invariants/001.md) | Doubles correctly | [{}](../{SOURCE}/{}) |\n",
        layout.function, layout.test
    );
    listed(&index, &row, "I002");
    fs::write(memory.join("Invariants/001.md"), DETAIL).unwrap();
}

fn install(layout: &Layout) -> (TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    git(&root, &["init", "-q", "-b", layout.base]);
    commit_identity(&root);
    fs::write(root.join(".gitignore"), IGNORED).unwrap();
    let language = layout.language;
    example(language, &root);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "base"]);
    let (skills, base, prefix) = (layout.skills, layout.base, layout.prefix);
    let initialized = invoke(
        &root,
        &[
            "init",
            "--key",
            "RIG",
            "--language",
            language,
            "--skills",
            skills,
            "--base",
            base,
            "--prefix",
            prefix,
        ],
    );
    assert_eq!(initialized.code, Some(0), "{}", initialized.output());
    just(&root, &["ledger", "new", "Attach the scaffold"]);
    just(&root, &["feature-start", "RIG-1-bootstrap"]);
    let bootstrap = format!("{prefix}RIG-1-bootstrap");
    assert_eq!(git(&root, &["branch", "--show-current"]), bootstrap);
    let copied = fs::read(installed_runtime(&root)).unwrap();
    assert!(copied == fs::read(worker()).unwrap());
    bind(&root, layout);
    (temp, root)
}

fn ready(root: &Path) {
    let commands: [&[&str]; 7] = [
        &["config-check"],
        &["doctor"],
        &["resume"],
        &["check", "--only", "ledger"],
        &["check"],
        &["lint"],
        &["run", "test"],
    ];
    for command in commands {
        let result = agentrig(root, command, "");
        assert_eq!(result.code, Some(0), "{command:?}: {}", result.output());
    }
    just(root, &["config-check"]);
    just(root, &["run", "test"]);
}

fn structure_is_scored(root: &Path, layout: &Layout) {
    let skill = root.join(layout.skills).join("clarify-structure/SKILL.md");
    assert!(skill.is_file(), "{}", skill.display());
    let recipe = consumer("just", root, &["lint-structure", SOURCE]);
    assert_eq!(recipe.code, Some(0), "{}", recipe.output());
    assert!(recipe.stdout.starts_with("total "), "{}", recipe.stdout);
    let direct = agentrig(root, &["lint-structure", SOURCE], "");
    assert_eq!(recipe.stdout, direct.stdout);
}

fn unsupported_extension_is_rejected(root: &Path, layout: &Layout) {
    let config = root.join(".agentrig/lint.yaml");
    let before = fs::read_to_string(&config).unwrap();
    let script = root.join(SOURCE).join("tool.sh");
    fs::write(&script, "if true; then echo example; fi\n").unwrap();
    let skill = format!("{}/refactor-long-function/SKILL.md", layout.skills);
    let rule = format!(
        "\n- id: unsupported\n  kind: function-lines\n  target: file\n  include: [\"{SOURCE}/**\"]\n  extensions: [\".sh\"]\n  warning: 40\n  warning_skill: \"{skill}\"\n  error_skill: \"{skill}\"\n"
    );
    fs::write(&config, before.clone() + &rule).unwrap();
    let rejected = agentrig(root, &["config-check"], "");
    assert_eq!(rejected.code, Some(2), "{}", rejected.output());
    let named = rejected.stderr.contains(".sh") && rejected.stderr.contains("handlers support");
    assert!(named, "{}", rejected.stderr);
    let supported = rule.replace("[\".sh\"]", "[\".rs\", \".py\"]");
    fs::write(&config, before.clone() + &supported).unwrap();
    let accepted = agentrig(root, &["config-check"], "");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    fs::remove_file(script).unwrap();
    fs::write(&config, before).unwrap();
}

fn hook(root: &Path, tool: &str, input: Value) -> String {
    let event = json!({"hook_event_name": "PreToolUse", "tool_name": tool,
        "tool_input": input, "cwd": root});
    let result = agentrig(root, &["hook", "--agent", "codex"], &event.to_string());
    assert_eq!(result.code, Some(0), "{}", result.output());
    result.stdout
}

// DECISION: D247
fn hooks(root: &Path) {
    let state = format!("{MEMORY}/State.md");
    let guidance = hook(root, "Write", json!({"file_path": state}));
    let edit_state = root.join(".agents/skills/edit-state/SKILL.md");
    assert!(
        guidance.contains(edit_state.to_str().unwrap()),
        "{guidance}"
    );
    let shell = |command: &str| hook(root, "exec_command", json!({"cmd": command}));
    assert!(shell("just run unknown").contains("deny"));
    assert!(shell("echo bypass").contains("deny"));
    assert!(!shell("just run test").contains("deny"));
    let entry = shell("just check --only lint");
    for expected in ["deny", "VAC check entry", "Do: run `just skill edit-state`"] {
        assert!(entry.contains(expected), "{expected}: {entry}");
    }
    assert!(!shell("just skill edit-state").contains("deny"));
    assert!(!shell("just check --only lint").contains("deny"));
    let skill = root.join(".agents/skills/refactor-large-directory/SKILL.md");
    let skill = skill.to_str().unwrap();
    let edit = |name: &str| {
        let path = format!("{SOURCE}/unit/{name}");
        hook(root, "Write", json!({"file_path": path}))
    };
    let first = edit("first");
    assert!(first.contains("deny") && first.contains(skill), "{first}");
    assert!(!shell("just skill refactor-large-directory").contains("deny"));
    assert!(!edit("second").contains("deny"));
    let printed = consumer("just", root, &["skill", "refactor-large-directory"]);
    let skill = fs::read_to_string(skill).unwrap();
    assert!(printed.stdout.contains(&skill), "{}", printed.output());
    let unknown = consumer("just", root, &["skill", "refactor-large-director"]);
    assert_ne!(unknown.code, Some(0), "{}", unknown.output());
    let listed = unknown.output().contains("refactor-large-directory, ");
    assert!(listed, "{}", unknown.output());
    reassessments(root);
}

// DECISION: D251
fn reassessments(root: &Path) {
    let stated = consumer("just", root, &["reassess", "the current approach"]);
    assert_eq!(stated.code, Some(0), "{}", stated.output());
    let blank = consumer("just", root, &["reassess", " "]);
    assert_ne!(blank.code, Some(0), "{}", blank.output());
    let refused = blank
        .output()
        .contains("a blank reassessment lifts no stop");
    assert!(refused, "{}", blank.output());
}

// DECISION: D293
fn repair_skill_prints_under_a_broken_configuration(root: &Path) {
    let config = root.join(".agentrig/oracles.yaml");
    let valid = fs::read_to_string(&config).unwrap();
    fs::write(&config, "I001:\n  surprise: 1\n").unwrap();
    let broken = agentrig(root, &["config-check"], "");
    assert_ne!(broken.code, Some(0), "{}", broken.output());
    let printed = agentrig(root, &["skill", "repair"], "");
    assert_eq!(printed.code, Some(0), "{}", printed.output());
    assert!(
        printed.stdout.contains("name: repair"),
        "{}",
        printed.output()
    );
    fs::write(&config, valid).unwrap();
}

// DECISION: D287
fn generated(root: &Path) -> Vec<String> {
    let listing = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
    ];
    let entries: Vec<String> = git(root, &listing)
        .lines()
        .filter(|entry| !entry.starts_with(".cache/") && !entry.starts_with(".tmp/"))
        .map(|entry| entry.trim_suffix('/').to_owned())
        .collect();
    let built = entries
        .iter()
        .any(|entry| GENERATED.iter().any(|name| entry.ends_with(name)));
    assert!(built, "{entries:?}");
    entries
}

fn removed(root: &Path, generated: &[String], output: &str) {
    for entry in generated {
        assert!(!root.join(entry).exists(), "{entry}: {output}");
        assert!(
            output.contains(&format!("  {entry} (")),
            "{entry}: {output}"
        );
    }
    let named =
        output.contains("removed ignored files, freeing") && output.contains("finished runs");
    assert!(named, "{output}");
}

// DECISION: D191
fn integrate(root: &Path, layout: &Layout) {
    git(root, &["add", "."]);
    just(root, &["check", "--staged"]);
    let attach = ["commit", "-qm", "RIG-1: Attach the scaffold"];
    let empty = consumer("git", root, &attach);
    assert_eq!(empty.code, Some(1), "{}", empty.output());
    let skill = root.join(layout.skills).join("edit-state/SKILL.md");
    let named = empty.stderr.contains(skill.to_str().unwrap());
    assert!(named, "{}", empty.stderr);
    describe_state(root, "Attach the scaffold.");
    git(root, &["add", "."]);
    let committed = consumer("git", root, &attach);
    assert_eq!(committed.code, Some(0), "{}", committed.output());
    let generated = generated(root);
    fs::remove_file(root.join("Ledger/Drafts/RIG-1.md")).unwrap();
    reviewed(root, "Ledger/Drafts/RIG-1");
    let merged = consumer("just", root, &["feature-merge"]);
    assert_eq!(merged.code, Some(0), "{}", merged.output());
    removed(root, &generated, &merged.stdout);
    assert_eq!(git(root, &["branch", "--show-current"]), layout.base);
    let bootstrap = format!("{}RIG-1-bootstrap", layout.prefix);
    let deleted = git_run(root, &["branch", "-D", &bootstrap]);
    assert_ne!(deleted.code, Some(0), "{}", deleted.output());
    just(root, &["ledger", "new", "Diverge the rules"]);
    just(root, &["feature-start", "RIG-2-next"]);
    let next = format!("{}RIG-2-next", layout.prefix);
    assert_eq!(git(root, &["branch", "--show-current"]), next);
    let cargo = root.join("Project/Cargo.toml").exists();
    assert_eq!(cargo, layout.language == "rust");
    let repeated = agentrig(root, &["init", "--key", "RIG"], "");
    assert_eq!(repeated.code, Some(2), "{}", repeated.output());
}

// DECISION: D202
fn test_words_only_name_tests(root: &Path, layout: &Layout) {
    let Foreign {
        file,
        code,
        arguments: [flag, value],
    } = layout.foreign;
    let marker = root.join("marker");
    let code = code.replace("{marker}", marker.to_str().unwrap());
    fs::write(root.join(file), code).unwrap();
    let foreign = consumer("just", root, &["run", "test", "--", flag, value]);
    assert_ne!(foreign.code, Some(0), "{}", foreign.output());
    assert!(!marker.exists(), "{}", foreign.output());
    let filtered = consumer("just", root, &["run", "test", "--", layout.target]);
    assert_eq!(filtered.code, Some(0), "{}", filtered.output());
    let report = filtered.output();
    assert!(report.contains("1 passed"), "{report}");
}

// DECISION: D195
fn differing_rules_are_refused(root: &Path, layout: &Layout) {
    let agents = fs::read_to_string(root.join("AGENTS.md")).unwrap();
    fs::write(root.join("CLAUDE.md"), agents + "Only for Claude Code.\n").unwrap();
    // DECISION: D246
    let approved = consumer("just", root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    describe_state(root, "Give Claude Code its own rule.");
    git(root, &["add", "."]);
    let refused = consumer("git", root, &["commit", "-qm", "RIG-2: Diverge the rules"]);
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    let skill = root.join(layout.skills).join("condense-markdown/SKILL.md");
    let named = refused.output().contains(skill.to_str().unwrap());
    assert!(named, "{}", refused.output());
}

fn deliver(layout: &Layout) {
    let (_temp, root) = install(layout);
    ready(&root);
    structure_is_scored(&root, layout);
    unsupported_extension_is_rejected(&root, layout);
    hooks(&root);
    repair_skill_prints_under_a_broken_configuration(&root);
    integrate(&root, layout);
    test_words_only_name_tests(&root, layout);
    differing_rules_are_refused(&root, layout);
}

#[test]
fn python_project_is_delivered_in_an_independent_layout() {
    deliver(&PYTHON);
}

#[test]
fn rust_project_is_delivered_in_an_independent_layout() {
    deliver(&RUST);
}
