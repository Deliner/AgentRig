// DECISION: D213
use super::modes::{approved, unhooked};
use super::{committed, delivered, installed, merge, read, start};
use crate::tests::{
    RECORD, configure, decide, describe_state, edit_yaml, git, invoke, run, runtime, synchronize,
};
use serde_json::{Value, json};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const CATALOG: &str = ".agentrig/commands.yaml";
const PROPOSAL: &str = ".cache/runtime/proposal";
const PROJECT_RECIPES: &str = ".agentrig/just/project.just";
const APPROVED: &str = ".cache/runtime/records/approved";
const CACHE: &str = "pub fn save(path: &Path, draft: &Path, text: &str) -> io::Result<()> {
    std::fs::write(draft, text)?;
    std::fs::rename(draft, path)
}
";
const ALLOWS: &str = "    // DECISION: D001 unsynced-rename\n";
const RENAMES: &str = "    std::fs::rename";
const ADDED: &str = "extra:\n  purpose: Run an approved addition\n  argv: [sh, -c, 'true']\n";

#[test]
fn a_change_of_enforcement_commits_only_with_the_content_the_user_approved() {
    let (_temp, root) = installed();
    start(&root, "enforcement");
    configure(&root, "commands", ADDED);
    synchronize(&root);
    let unapproved = committed(&root, "unapproved");
    assert_eq!(unapproved.code, Some(1), "{}", unapproved.output());
    let skill = root.join(".agentrig/skills/propose-protected-change/SKILL.md");
    for named in [CATALOG, skill.to_str().unwrap()] {
        assert!(unapproved.stderr.contains(named), "{}", unapproved.stderr);
    }
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    assert!(approved.stdout.contains(CATALOG), "{}", approved.stdout);
    let accepted = committed(&root, "approved");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    configure(
        &root,
        "commands",
        "later:\n  purpose: Run later\n  argv: [sh, -c, 'true']\n",
    );
    let changed = committed(&root, "changed after approval");
    assert_eq!(changed.code, Some(1), "{}", changed.output());
    fs::write(root.join(APPROVED), "{").unwrap();
    let unreadable = committed(&root, "unreadable approval");
    assert_ne!(unreadable.code, Some(0), "{}", unreadable.output());
    assert!(
        unreadable.stderr.contains(APPROVED),
        "{}",
        unreadable.stderr
    );
}

#[test]
fn a_protected_change_committed_around_the_hook_is_not_merged_until_the_user_approves_it() {
    let (_temp, root) = installed();
    start(&root, "around");
    configure(&root, "commands", ADDED);
    synchronize(&root);
    describe_state(&root, "A test VAC.");
    git(&root, &["add", "."]);
    unhooked(&root, "around");
    let base = git(&root, &["rev-parse", "trunk"]);
    let refused = delivered(&root);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    for named in [CATALOG, "has not approved", "Nothing was merged"] {
        assert!(refused.stderr.contains(named), "{}", refused.stderr);
    }
    assert_eq!(git(&root, &["rev-parse", "trunk"]), base);
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    for named in ["already committed on this branch", CATALOG] {
        assert!(approved.stdout.contains(named), "{}", approved.stdout);
    }
    merge(&root);
}

fn guarded(name: &str, text: &str) -> (TempDir, PathBuf) {
    let (temp, root) = installed();
    configure(&root, "hooks", &format!("protected: [{name}]\n"));
    synchronize(&root);
    fs::write(root.join(name), text).unwrap();
    git(&root, &["add", "."]);
    unhooked(&root, "guarded");
    (temp, root)
}

#[test]
fn an_approved_commit_merges_after_a_rebase_over_another_change_of_the_same_file() {
    let guarded_file = "guarded.txt";
    let (_temp, root) = guarded(guarded_file, "one\ntwo\nthree\nfour\nfive\n");
    let edits = [("first", "one"), ("last", "five")];
    for (branch, line) in edits {
        start(&root, branch);
        let edited = read(&root, guarded_file).replace(line, branch);
        fs::write(root.join(guarded_file), edited).unwrap();
        approved(&root);
        git(&root, &["switch", "-q", "trunk"]);
    }
    for (branch, _) in edits {
        git(&root, &["switch", "-q", &format!("task/{branch}")]);
        merge(&root);
    }
    let merged = "first\ntwo\nthree\nfour\nlast\n";
    assert_eq!(read(&root, guarded_file), merged);
}

#[cfg(target_os = "macos")]
#[test]
fn a_protected_file_stored_under_a_decomposed_name_waits_for_the_users_approval() {
    let (_temp, root) = guarded("\u{439}.txt", "one\n");
    let decomposed = root.join("\u{438}\u{306}.txt");
    fs::remove_file(&decomposed).unwrap();
    fs::write(&decomposed, "one\n").unwrap();
    start(&root, "decomposed");
    fs::write(&decomposed, "two\n").unwrap();
    let refused = committed(&root, "unapproved");
    assert_eq!(refused.code, Some(1), "{}", refused.output());
    let named = refused.stderr.contains("has not approved");
    assert!(named, "{}", refused.stderr);
    approved(&root);
}

#[test]
fn the_north_star_of_an_initialized_project_commits_only_after_the_user_approves_it() {
    let (_temp, root) = installed();
    start(&root, "purpose");
    let north_star = "Ledger/NorthStar.md";
    let purpose = "# North Star\n\nWhy the project exists.\n";
    fs::write(root.join(north_star), purpose).unwrap();
    let unapproved = committed(&root, "unapproved");
    assert_eq!(unapproved.code, Some(1), "{}", unapproved.output());
    let named = unapproved.stderr.contains(north_star);
    assert!(named, "{}", unapproved.stderr);
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    let accepted = committed(&root, "approved");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
}

fn refuses_a_waiting_operation(root: &Path, excepted: &Path) {
    let operation = root.join(".cache/runtime/git-operation.json");
    let kept = fs::read_to_string(excepted).unwrap();
    fs::create_dir_all(operation.parent().unwrap()).unwrap();
    fs::write(&operation, r#"["reset", "--hard"]"#).unwrap();
    let refused = invoke(root, &["approve"]);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    assert!(refused.stderr.contains("nothing ran"), "{}", refused.stderr);
    assert_eq!(fs::read_to_string(excepted).unwrap(), kept);
    fs::remove_file(operation).unwrap();
}

// DECISION: D286
#[test]
fn a_new_lint_exception_commits_only_after_the_user_approves_its_line() {
    let (_temp, root) = installed();
    start(&root, "exception");
    let listed = "\n## Исключения\n\n[exception panic-path](../../probe.yaml)\n";
    let record = format!("{RECORD}{listed}");
    decide(&root.join("Ledger"));
    fs::write(root.join("Ledger/Decisions/001.md"), record).unwrap();
    let probe = root.join("probe.yaml");
    fs::write(&probe, "# DECISION: D001 panic-path\nkey: value\n").unwrap();
    let shown = "probe.yaml:1 D001 panic-path above key: value";
    let unapproved = committed(&root, "unapproved");
    assert_eq!(unapproved.code, Some(1), "{}", unapproved.output());
    assert!(unapproved.stderr.contains(shown), "{}", unapproved.stderr);
    refuses_a_waiting_operation(&root, &probe);
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    assert!(approved.stdout.contains(shown), "{}", approved.stdout);
    let accepted = committed(&root, "approved");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    fs::write(&probe, "# DECISION: D001 panic-path\nkey: changed\n").unwrap();
    let edited = committed(&root, "edited");
    assert_eq!(edited.code, Some(1), "{}", edited.output());
    assert!(
        edited.stderr.contains("above key: changed"),
        "{}",
        edited.stderr
    );
    fs::write(&probe, "key: changed\n").unwrap();
    fs::write(root.join("Ledger/Decisions/001.md"), RECORD).unwrap();
    fs::write(root.join("mark.yaml"), "# DECISION: D001\n").unwrap();
    let removed = committed(&root, "removed");
    assert_eq!(removed.code, Some(0), "{}", removed.output());
}

fn unsynced(root: &Path, source: &str) -> usize {
    fs::write(root.join("src/cache.rs"), source).unwrap();
    git(root, &["add", "."]);
    let linted = invoke(root, &["lint", "--json"]);
    let findings: Vec<Value> = serde_json::from_str(&linted.stdout).unwrap();
    let found = i32::from(!findings.is_empty());
    assert_eq!(linted.code, Some(found), "{}", linted.output());
    findings.len()
}

fn recorded(root: &Path, reason: &str) {
    let listed = "\n## Исключения\n\n[exception unsynced-rename](../../src/cache.rs)\n";
    let reasoned = RECORD.replace("## Почему\n\nText.", &format!("## Почему\n\n{reason}"));
    fs::write(
        root.join("Ledger/Decisions/001.md"),
        format!("{reasoned}{listed}"),
    )
    .unwrap();
}

fn refused(root: &Path, commit: &str, named: &[&str]) {
    let refused = committed(root, commit);
    assert_eq!(refused.code, Some(1), "{commit}: {}", refused.output());
    for named in named {
        assert!(refused.output().contains(named), "{}", refused.output());
    }
}

// INVARIANT: I035
#[test]
fn an_unsynced_rename_is_allowed_only_by_an_approved_exception_with_its_reason() {
    let (_temp, root) = installed();
    edit_yaml(&root.join(".agentrig/lint.yaml"), |lint: &mut Value| {
        let rules = lint["rules"].as_array_mut().unwrap();
        rules.retain(|rule| rule["id"] == "unsynced-rename");
        assert_eq!(rules.len(), 1);
    });
    git(&root, &["add", "."]);
    unhooked(&root, "one rule");
    start(&root, "cache");
    decide(&root.join("Ledger"));
    fs::create_dir_all(root.join("src")).unwrap();
    let excepted = CACHE.replace(RENAMES, &[ALLOWS, RENAMES].concat());
    assert_eq!(unsynced(&root, CACHE), 1);
    assert_eq!(unsynced(&root, &excepted), 0);
    let shown = "D001 unsynced-rename above std::fs::rename(draft, path)";
    let reason = "A lost cache is built again.";
    recorded(&root, reason);
    refused(&root, "unapproved", &["has not approved", shown]);
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    assert!(approved.stdout.contains(shown), "{}", approved.stdout);
    recorded(&root, "");
    refused(&root, "unreasoned", &["001.md: empty section"]);
    recorded(&root, reason);
    let accepted = committed(&root, "approved");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
    assert_eq!(unsynced(&root, &excepted), 0);
    fs::write(root.join("src/other.rs"), &excepted).unwrap();
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    let unlisted = "an exception counts only when its decision lists it";
    refused(&root, "unlisted", &[unlisted]);
}

fn propose(root: &Path, name: &str, content: &str) {
    let file = root.join(PROPOSAL).join(name);
    let event = json!({"hook_event_name": "PreToolUse", "tool_name": "Write",
        "tool_input": {"file_path": file}, "cwd": root});
    let mut hook = runtime(root, &["hook", "--agent", "claude-code"]);
    let answered = run(&mut hook, &event.to_string());
    assert_eq!(answered.code, Some(0), "{}", answered.output());
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
}

#[test]
fn approve_keeps_a_change_made_after_the_agent_wrote_its_proposal() {
    let (_temp, root) = installed();
    start(&root, "newer");
    let original = read(&root, CATALOG);
    propose(&root, CATALOG, &format!("{original}{ADDED}"));
    let newer = format!("{original}# A note of the user\n");
    fs::write(root.join(CATALOG), &newer).unwrap();
    propose(&root, CATALOG, &format!("{original}{ADDED}\n"));
    let refused = invoke(&root, &["approve"]);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    let named = format!("{CATALOG} changed after its proposal was made");
    assert!(refused.stderr.contains(&named), "{}", refused.stderr);
    assert_eq!(read(&root, CATALOG), newer);
    fs::remove_file(root.join(PROPOSAL).join(CATALOG)).unwrap();
    propose(&root, CATALOG, &format!("{newer}{ADDED}"));
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    let applied = format!("applied from the proposal: {CATALOG}");
    assert!(approved.stdout.contains(&applied), "{}", approved.stdout);
    assert_eq!(read(&root, CATALOG), format!("{newer}{ADDED}"));
}

#[test]
fn an_approval_that_cannot_be_recorded_restores_the_files_and_can_be_repeated() {
    let (_temp, root) = installed();
    start(&root, "unrecorded");
    let original = read(&root, CATALOG);
    let extended = format!("{original}{ADDED}");
    propose(&root, CATALOG, &extended);
    let record = root.join(APPROVED);
    let kept = record.with_extension("kept");
    fs::rename(&record, &kept).unwrap();
    fs::create_dir(&record).unwrap();
    let failed = invoke(&root, &["approve"]);
    assert_ne!(failed.code, Some(0), "{}", failed.output());
    assert!(failed.stderr.contains("restored"), "{}", failed.stderr);
    assert_eq!(read(&root, CATALOG), original);
    fs::remove_dir(&record).unwrap();
    fs::rename(&kept, &record).unwrap();
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    assert_eq!(read(&root, CATALOG), extended);
    let accepted = committed(&root, "recorded");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
}

#[test]
fn approve_refuses_a_whole_proposal_that_reaches_git_or_the_records() {
    let (_temp, root) = installed();
    start(&root, "smuggled");
    let original = read(&root, CATALOG);
    let settings = read(&root, ".git/config");
    let mode = ".cache/runtime/records/mode";
    for name in [mode, ".git/config"] {
        propose(&root, CATALOG, &format!("{original}{ADDED}"));
        propose(&root, name, "\"master\"");
        let refused = invoke(&root, &["approve"]);
        assert_ne!(refused.code, Some(0), "{name}: {}", refused.output());
        assert!(refused.stderr.contains(name), "{}", refused.stderr);
        assert_eq!(read(&root, CATALOG), original, "{name}");
        assert_eq!(read(&root, ".git/config"), settings, "{name}");
        assert!(!root.join(mode).exists(), "{name}");
        fs::remove_file(root.join(PROPOSAL).join(name)).unwrap();
    }
}

#[test]
fn approve_applies_a_valid_proposal_and_restores_the_files_after_an_invalid_one() {
    let (_temp, root) = installed();
    start(&root, "proposal");
    let original = read(&root, CATALOG);
    let catalog = root.join(CATALOG);
    let inode = || fs::metadata(&catalog).unwrap().ino();
    let mode = || fs::metadata(&catalog).unwrap().permissions().mode();
    let permissions = mode();
    let proposed = root.join(PROPOSAL).join(CATALOG);
    propose(&root, CATALOG, "read:\n  argv: []\n");
    let before = fs::File::open(&catalog).unwrap();
    let invalid = invoke(&root, &["approve"]);
    assert_ne!(invalid.code, Some(0), "{}", invalid.output());
    assert!(invalid.stderr.contains("restored"), "{}", invalid.stderr);
    assert_eq!(read(&root, CATALOG), original);
    assert_ne!(inode(), before.metadata().unwrap().ino());
    assert_eq!(mode(), permissions);
    assert!(proposed.exists());
    let extended = format!("{original}{ADDED}");
    fs::write(&proposed, &extended).unwrap();
    let before = fs::File::open(&catalog).unwrap();
    let applied = invoke(&root, &["approve"]);
    assert_eq!(applied.code, Some(0), "{}", applied.output());
    assert_eq!(read(&root, CATALOG), extended);
    assert_ne!(inode(), before.metadata().unwrap().ino());
    assert_eq!(mode(), permissions);
    assert!(!root.join(PROPOSAL).exists());
    let recipes = read(&root, PROJECT_RECIPES);
    assert!(recipes.contains("\nextra:"), "{recipes}");
    let accepted = committed(&root, "proposed");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
}

#[test]
fn approve_refuses_a_proposal_the_generator_refuses_and_keeps_a_hand_edited_recipe() {
    let (_temp, root) = installed();
    start(&root, "renewal");
    let original = read(&root, CATALOG);
    let recipes = read(&root, PROJECT_RECIPES);
    let proposed = root.join(PROPOSAL).join(CATALOG);
    let clashing = "check:\n  purpose: Take a rig name\n  argv: [sh, -c, 'true']\n";
    propose(&root, CATALOG, &format!("{original}{clashing}"));
    let refused = invoke(&root, &["approve"]);
    assert_ne!(refused.code, Some(0), "{}", refused.output());
    for named in ["restored", "check"] {
        assert!(refused.stderr.contains(named), "{}", refused.stderr);
    }
    assert_eq!(read(&root, CATALOG), original);
    assert_eq!(read(&root, PROJECT_RECIPES), recipes);
    assert!(proposed.exists());
    fs::write(&proposed, format!("{original}{ADDED}")).unwrap();
    let edited = format!("{recipes}\n");
    fs::write(root.join(PROJECT_RECIPES), &edited).unwrap();
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    assert_eq!(read(&root, PROJECT_RECIPES), edited);
}

fn edited(root: &Path, module: &str, edit: impl FnOnce(&mut Value)) {
    edit_yaml(&root.join(".agentrig").join(format!("{module}.yaml")), edit);
}

fn probe(checks: &mut Value) -> &mut Value {
    let all = checks.as_array_mut().unwrap();
    all.iter_mut().find(|check| check["id"] == "probe").unwrap()
}

fn weakenings() -> [(&'static str, fn(&Path)); 6] {
    let checks = ".agentrig/checks.yaml";
    [
        (CATALOG, |root| {
            edited(root, "commands", |all| {
                all["probe"]["argv"] = json!(["sh", "--version"])
            });
        }),
        (checks, |root| {
            edited(root, "checks", |all| probe(all)["include"] = json!([]));
        }),
        (checks, |root| {
            edited(root, "checks", |all| probe(all)["warning"] = json!(true));
        }),
        (checks, |root| {
            edited(root, "checks", |all| probe(all)["affected"] = json!([]));
        }),
        ("differences.yaml", |root| {
            fs::write(root.join("differences.yaml"), "- reason: any\n").unwrap();
        }),
        (".agentrig/lint.yaml", |root| {
            let lint = read(root, ".agentrig/lint.yaml").replacen("error: 120", "error: 1000", 1);
            fs::write(root.join(".agentrig/lint.yaml"), lint).unwrap();
        }),
    ]
}

#[test]
fn a_change_of_check_settings_commits_only_with_the_users_approval() {
    let (_temp, root) = installed();
    edited(&root, "commands", |all| {
        all["probe"]["accepts_args"] = json!(true)
    });
    edited(&root, "checks", |checks| {
        probe(checks)["affected"] = json!([{"include": ["**"], "targets": ["probe"]}]);
    });
    fs::write(root.join("differences.yaml"), "- reason: listed\n").unwrap();
    configure(&root, "hooks", "protected: [differences.yaml]\n");
    synchronize(&root);
    git(&root, &["add", "."]);
    let unhooked = ["-c", "core.hooksPath=/dev/null"];
    git(&root, &[&unhooked[..], &["commit", "-qm", "base"]].concat());
    start(&root, "settings");
    let examples = weakenings();
    for (path, weaken) in examples {
        weaken(&root);
        let refused = committed(&root, "weakened");
        assert_eq!(refused.code, Some(1), "{path}: {}", refused.output());
        assert!(refused.stderr.contains(path), "{path}: {}", refused.stderr);
        git(&root, &["reset", "-q", "--hard"]);
    }
    let (_, weaken) = examples[3];
    weaken(&root);
    let approved = invoke(&root, &["approve"]);
    assert_eq!(approved.code, Some(0), "{}", approved.output());
    let accepted = committed(&root, "approved");
    assert_eq!(accepted.code, Some(0), "{}", accepted.output());
}

const BASELINE: &str = "lint-baseline.yaml";

#[test]
fn a_leftover_lint_baseline_needs_no_approval_and_accepts_no_error() {
    let (_temp, root) = installed();
    start(&root, "baseline");
    let accepting = "markdown-width:\n  README.md: 1\n";
    fs::write(root.join(BASELINE), accepting).unwrap();
    let added = committed(&root, "added");
    assert_eq!(added.code, Some(0), "{}", added.output());
    fs::write(root.join("README.md"), format!("{}\n", "x".repeat(130))).unwrap();
    edit_yaml(&root.join(".agentrig/lint.yaml"), |lint: &mut Value| {
        let rules = lint["rules"].as_array_mut().unwrap().iter_mut();
        for empty in rules.filter_map(|rule| rule.get_mut("empty")?.as_array_mut()) {
            empty.retain(|entry| entry != "**/README.md");
        }
    });
    let wide = committed(&root, "wide");
    assert_eq!(wide.code, Some(1), "{}", wide.output());
    assert!(
        wide.output().contains("markdown-width"),
        "{}",
        wide.output()
    );
    git(&root, &["reset", "-q", "--hard"]);
    fs::write(root.join(BASELINE), "markdown-width:\n  README.md: 2\n").unwrap();
    let raised = committed(&root, "raised");
    assert_eq!(raised.code, Some(0), "{}", raised.output());
    fs::remove_file(root.join(BASELINE)).unwrap();
    let removed = committed(&root, "removed");
    assert_eq!(removed.code, Some(0), "{}", removed.output());
}
