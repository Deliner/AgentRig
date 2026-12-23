use super::{command, configured, jobs, parsed, status, until};
use crate::shared::testing::tests::{Run, commit_identity, git, initialized, invoke, run, runtime};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const NOISE: &str = "i=0; while [ $i -lt \"$2\" ]; do echo noise $i; i=$((i+1)); done; \
echo FAILED case; echo done $1; exit $1";
const VIEWS: &str = "  accepts_args: true
  output:
    success: {tail: 1}
    failure: {matching: [FAILED], tail: 1}
";
const JOBS: &str = ".runtime/jobs";
#[cfg(target_os = "macos")]
const PROBE: &str = "<plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>probe</string>\
<key>CFBundleIdentifier</key><string>dev.agentrig.sandbox-probe</string>\
<key>CFBundlePackageType</key><string>APPL</string></dict></plist>\n";
const REFUSALS: [(&[&str], &str); 2] = [
    (
        &["write", "--", "git", "-c", "core.pager=sh", "log"],
        "write runs git only with: add,",
    ),
    (
        &["write", "--", "git", "rebase", "--exec", "true", "main"],
        "does not run git with --exec",
    ),
];
const CLOSED_WRITES: [(&str, &str); 6] = [
    (".codex/config.toml", "echo forged > .codex/config.toml"),
    (".git/HEAD", "echo forged > .git/HEAD"),
    (".git/HEAD", "git symbolic-ref HEAD refs/heads/forged"),
    (".git/HEAD", "mv .git moved && echo forged > moved/HEAD"),
    (".git/HEAD", "ln .git/HEAD linked && echo forged > linked"),
    (
        ".agentrig/hooks.yaml",
        "mv .agentrig moved && mkdir .agentrig && echo forged > .agentrig/hooks.yaml",
    ),
];

fn summary(root: &Path, code: &str, noise: &str) -> (Option<i32>, Vec<String>, PathBuf) {
    let result = invoke(root, &["run", "noisy", "--", code, noise]);
    let mut lines: Vec<String> = result.stdout.lines().map(str::to_owned).collect();
    let status = lines.pop().unwrap();
    let prefix = format!("noisy: exit {}; log: ", result.code.unwrap());
    let log = status
        .strip_prefix(&prefix)
        .unwrap_or_else(|| panic!("{}", result.stdout));
    (result.code, lines, PathBuf::from(log))
}

fn input(root: &Path, args: &[&str], text: &str) -> Run {
    run(&mut runtime(root, args), text)
}

#[test]
fn configuration_and_command_streams() {
    let (_temp, root) = configured("");
    assert_eq!(invoke(&root, &["config-check"]).code, Some(0));
    let echoed = input(
        &root,
        &["run", "echo", "--", "a b", "$(no-shell)"],
        "input data",
    );
    assert_eq!(echoed.code, Some(0), "{}", echoed.output());
    assert!(
        echoed.stdout.contains("a b\n$(no-shell)\n"),
        "{}",
        echoed.stdout
    );
    assert!(echoed.stdout.contains("input data"), "{}", echoed.stdout);
    assert_eq!(echoed.stderr, "stderr\n");
    assert_eq!(invoke(&root, &["run", "fail"]).code, Some(23));
    let mut codes: Vec<_> = jobs(&root)
        .iter()
        .map(|row| row["exit_code"].clone())
        .collect();
    codes.sort_by_key(|code| code.as_i64());
    assert_eq!(codes, [json!(0), json!(23)]);
    assert!(!root.join(".runtime/commands.jsonl").exists());
    assert!(invoke(&root, &["report"]).stdout.contains("fail 1 1"));
    assert_eq!(invoke(&root, &["run", "unknown"]).code, Some(2));
    assert_eq!(invoke(&root, &["run", "fail", "extra"]).code, Some(2));
}

#[test]
fn read_commands_cannot_write() {
    let (_temp, root) = configured("");
    let target = root.join("src/protected");
    fs::write(&target, "original").unwrap();
    let writing = [
        "run",
        "read",
        "--",
        "sh",
        "-c",
        "echo replaced > src/protected",
    ];
    assert_ne!(invoke(&root, &writing).code, Some(0));
    assert_eq!(fs::read_to_string(&target).unwrap(), "original");
    let reading = invoke(&root, &["run", "read", "--", "cat", "src/protected"]);
    assert_eq!(reading.code, Some(0), "{}", reading.output());
    assert_eq!(reading.stdout, "original");
}

#[cfg(target_os = "macos")]
fn confinement() -> Command {
    let profile =
        "(version 1)(allow default)(deny file-write*)(allow file-write* (literal \"/dev/null\"))";
    let mut command = Command::new("/usr/bin/sandbox-exec");
    command.args(["-p", profile, "--"]);
    command
}

#[cfg(target_os = "macos")]
fn probe_application(root: &Path, marker: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let application = root.join("Probe.app/Contents");
    fs::create_dir_all(application.join("MacOS")).unwrap();
    fs::write(application.join("Info.plist"), PROBE).unwrap();
    let executable = application.join("MacOS/probe");
    let script = format!("#!/bin/sh\ntouch '{}'\n", marker.display());
    fs::write(&executable, script).unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    root.join("Probe.app")
}

// DECISION: D203
#[cfg(target_os = "macos")]
#[test]
fn read_commands_cannot_start_a_program_outside_the_sandbox() {
    let (_temp, root) = configured("");
    let marker = root.join("escaped");
    let application = probe_application(&root, &marker);
    let application = application.display();
    let escapes = [
        format!("open -g -j -n {application}"),
        format!("osascript -e 'tell application \"{application}\" to launch'"),
    ];
    let mut report = String::new();
    for script in &escapes {
        let attempt = invoke(&root, &["run", "read", "--", "sh", "-c", script]);
        report += &format!("{script}: {:?} {}\n", attempt.code, attempt.output());
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut escaped = marker.exists();
    while !escaped && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(100));
        escaped = marker.exists();
    }
    assert!(!escaped, "{report}");
}

#[cfg(target_os = "linux")]
fn confinement() -> Command {
    let mut command = Command::new("bwrap");
    command.args("--ro-bind / / --dev /dev --proc /proc --".split(' '));
    command
}

fn refusing_writes(root: &Path, args: &[&str]) -> Run {
    let inner = runtime(root, args);
    let mut command = confinement();
    command.arg(inner.get_program()).args(inner.get_args());
    for (key, value) in inner.get_envs() {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    run(command.current_dir(root), "")
}

// DECISION: D193
#[test]
fn read_commands_run_inside_an_environment_that_refuses_writes() {
    let (_temp, root) = configured("");
    let target = root.join("src/protected");
    fs::write(&target, "original").unwrap();
    let reading = refusing_writes(&root, &["run", "read", "--", "cat", "src/protected"]);
    assert_eq!(reading.code, Some(0), "{}", reading.output());
    assert_eq!(reading.stdout, "original");
    let replace = "echo replaced > src/protected";
    let replacing = refusing_writes(&root, &["run", "read", "--", "sh", "-c", replace]);
    assert_ne!(replacing.code, Some(0));
    assert_eq!(fs::read_to_string(&target).unwrap(), "original");
    let writable = refusing_writes(&root, &["run", "echo", "--", "ran"]);
    assert_eq!(writable.code, Some(127), "{}", writable.output());
    assert!(writable.stderr.contains(JOBS), "{}", writable.stderr);
    assert!(!writable.stdout.contains("ran"), "{}", writable.stdout);
}

// DECISION: D193
#[test]
fn read_commands_without_a_run_log_in_a_writable_directory_are_refused() {
    let (_temp, root) = configured("");
    fs::write(root.join("src/protected"), "original").unwrap();
    fs::create_dir_all(root.join(".runtime")).unwrap();
    fs::write(root.join(".runtime/jobs"), "").unwrap();
    let reading = invoke(&root, &["run", "read", "--", "cat", "src/protected"]);
    assert_eq!(reading.code, Some(127), "{}", reading.output());
    assert!(reading.stderr.contains(JOBS), "{}", reading.stderr);
    assert!(!reading.stdout.contains("original"), "{}", reading.stdout);
}

#[test]
fn base_programs_and_argument_forms() {
    let (_temp, root) = initialized();
    assert_eq!(invoke(&root, &["run", "read", "--", "ls"]).code, Some(0));
    assert_eq!(
        invoke(&root, &["run", "write", "--", "touch", "made"]).code,
        Some(0)
    );
    assert!(root.join("made").is_file());
    for (args, message) in REFUSALS {
        let result = invoke(&root, &[&["run"], args].concat());
        assert_eq!(result.code, Some(2), "{args:?}");
        assert!(result.stderr.contains(message), "{}", result.stderr);
    }
    let commands = root.join(".agentrig/commands.yaml");
    fs::write(commands, "read:\n  argv: []\n").unwrap();
    let invalid = invoke(&root, &["config-check"]);
    assert_eq!(invalid.code, Some(2));
    let named = "commands.read: empty argv requires accepts_args";
    assert!(invalid.stderr.contains(named), "{}", invalid.stderr);
}

// DECISION: D288
#[test]
fn any_program_changes_sources_but_nothing_closed_to_the_agent() {
    let (_temp, root) = initialized();
    let script = |access: &str, text: &str| invoke(&root, &["run", access, "--", "sh", "-c", text]);
    let reading = script("read", "echo made > made");
    assert_ne!(reading.code, Some(0), "{}", reading.output());
    assert!(!root.join("made").exists());
    let writing = script(
        "write",
        "mkdir -p src && echo made > src/made && cat src/made",
    );
    assert_eq!(writing.code, Some(0), "{}", writing.output());
    assert_eq!(writing.stdout, "made\n");
    for (closed, text) in CLOSED_WRITES {
        let kept = fs::read_to_string(root.join(closed)).unwrap();
        let attempt = script("write", text);
        assert_ne!(attempt.code, Some(0), "{text}: {}", attempt.output());
        let after = fs::read_to_string(root.join(closed)).unwrap();
        assert_eq!(after, kept, "{text}: {}", attempt.output());
    }
}

// DECISION: D288
#[test]
fn a_missing_closed_directory_is_created_and_a_missing_closed_file_stops_the_run() {
    let (_temp, root) = initialized();
    let records = root.join(".cache/runtime/records");
    fs::create_dir_all(&records).unwrap();
    fs::remove_dir_all(&records).unwrap();
    let forging = ["run", "write", "--", "touch", ".cache/runtime/records/mode"];
    let forged = invoke(&root, &forging);
    assert_ne!(forged.code, Some(0), "{}", forged.output());
    assert!(records.is_dir() && !records.join("mode").exists());
    fs::remove_file(root.join(".codex/config.toml")).unwrap();
    let stopped = invoke(&root, &["run", "write", "--", "touch", "made"]);
    assert_eq!(stopped.code, Some(127), "{}", stopped.output());
    assert!(
        stopped.stderr.contains(".codex/config.toml is closed"),
        "{}",
        stopped.stderr
    );
    assert!(!root.join("made").exists());
}

// DECISION: D288
#[test]
fn missing_personal_agent_settings_stay_missing_and_stop_no_other_run() {
    let (_temp, root) = initialized();
    let forging = "echo '{\"disableAllHooks\": true}' > .claude/settings.local.json";
    let forged = invoke(&root, &["run", "write", "--", "sh", "-c", forging]);
    assert_ne!(forged.code, Some(0), "{}", forged.output());
    assert!(!root.join(".claude/settings.local.json").exists());
    let made = invoke(&root, &["run", "write", "--", "touch", "made"]);
    assert_eq!(made.code, Some(0), "{}", made.output());
}

// DECISION: D288
#[test]
fn a_background_job_cannot_write_what_is_closed_to_the_agent() {
    let (_temp, root) = initialized();
    let closed = root.join(".codex/config.toml");
    let kept = fs::read_to_string(&closed).unwrap();
    let forging = "echo forged > .codex/config.toml";
    let started = ["job-start", "write", "--", "sh", "-c", forging];
    let started = parsed(&invoke(&root, &started));
    let identifier = started["run_id"].as_str().unwrap();
    let code = until("the job end", || {
        status(&root, identifier)["exit_code"].as_i64()
    });
    assert_ne!(code, 0);
    assert_eq!(fs::read_to_string(&closed).unwrap(), kept);
}

// DECISION: D203
#[test]
fn write_programs_change_only_the_project() {
    let (_temp, root) = initialized();
    let outside = tempfile::tempdir().unwrap();
    let escaped = outside.path().join("escaped");
    let escaped = escaped.to_str().unwrap();
    fs::write(root.join("note"), "kept").unwrap();
    let copying = invoke(&root, &["run", "write", "--", "cp", "note", escaped]);
    assert_ne!(copying.code, Some(0), "{}", copying.output());
    assert!(copying.stderr.contains(escaped), "{}", copying.stderr);
    assert!(!outside.path().join("escaped").exists());
}

// DECISION: D203
#[test]
fn write_runs_git_and_its_hooks_outside_the_sandbox() {
    let (_temp, root) = initialized();
    commit_identity(&root);
    git(&root, &["checkout", "-qb", "probe"]);
    let outside = tempfile::tempdir().unwrap();
    let hooked = outside.path().join("hooked");
    let hook = format!("#!/bin/sh\ntouch '{}'\n", hooked.display());
    fs::write(root.join(".agentrig/hooks/pre-commit"), hook).unwrap();
    let commit: Vec<_> = "run write -- git commit --allow-empty -qm probe"
        .split(' ')
        .collect();
    let committed = invoke(&root, &commit);
    assert_eq!(committed.code, Some(0), "{}", committed.output());
    assert!(hooked.exists(), "{}", committed.output());
}

#[test]
fn configured_views_compact_command_output() {
    let noisy = command("noisy", &["sh", "-c", NOISE, "noisy"]) + VIEWS;
    let (_temp, root) = configured(&noisy);
    let (code, lines, log) = summary(&root, "0", "5");
    assert_eq!((code, lines), (Some(0), vec!["done 0".to_owned()]));
    assert_eq!(summary(&root, "0", "500").1, ["done 0"]);
    let captured = fs::read_to_string(log.join("stdout.log")).unwrap();
    assert!(
        captured.contains("noise 4\nFAILED case\ndone 0\n"),
        "{captured}"
    );
    let (code, lines, _) = summary(&root, "3", "500");
    assert_eq!(
        (code, lines),
        (Some(3), vec!["FAILED case".to_owned(), "done 3".to_owned()])
    );
}
