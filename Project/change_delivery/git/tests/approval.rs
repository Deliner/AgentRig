// DECISION: D213
use super::{DECISION, committed, installed, read, start};
use crate::shared::testing::tests::{configure, edit_yaml, git, invoke, synchronize};
use serde_json::{Value, json};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::{fs, path::Path};

const CATALOG: &str = ".agentrig/commands.yaml";
const PROPOSAL: &str = ".cache/runtime/proposal";
const PROJECT_RECIPES: &str = ".agentrig/just/project.just";
const RECORD: &str = ".cache/runtime/records/approved";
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
    fs::write(root.join(RECORD), "{").unwrap();
    let unreadable = committed(&root, "unreadable approval");
    assert_ne!(unreadable.code, Some(0), "{}", unreadable.output());
    assert!(unreadable.stderr.contains(RECORD), "{}", unreadable.stderr);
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

// DECISION: D267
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

// DECISION: D220
#[test]
fn a_new_lint_exception_commits_only_after_the_user_approves_its_line() {
    let (_temp, root) = installed();
    start(&root, "exception");
    let row = "| [D001](Decisions/001.md) | Choice | [exception panic-path](../probe.yaml) |\n";
    let index = read(&root, "Ledger/Decisions.md");
    fs::write(root.join("Ledger/Decisions.md"), format!("{index}{row}")).unwrap();
    fs::create_dir_all(root.join("Ledger/Decisions")).unwrap();
    fs::write(root.join("Ledger/Decisions/001.md"), DECISION).unwrap();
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
    let unlisted = read(&root, "Ledger/Decisions.md").replace("exception panic-path", "file");
    fs::write(root.join("Ledger/Decisions.md"), unlisted).unwrap();
    let removed = committed(&root, "removed");
    assert_eq!(removed.code, Some(0), "{}", removed.output());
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
    fs::create_dir_all(proposed.parent().unwrap()).unwrap();
    fs::write(&proposed, "read:\n  argv: []\n").unwrap();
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

// DECISION: D265
#[test]
fn approve_refuses_a_proposal_the_generator_refuses_and_keeps_a_hand_edited_recipe() {
    let (_temp, root) = installed();
    start(&root, "renewal");
    let original = read(&root, CATALOG);
    let recipes = read(&root, PROJECT_RECIPES);
    let proposed = root.join(PROPOSAL).join(CATALOG);
    fs::create_dir_all(proposed.parent().unwrap()).unwrap();
    let clashing = "check:\n  purpose: Take a rig name\n  argv: [sh, -c, 'true']\n";
    fs::write(&proposed, format!("{original}{clashing}")).unwrap();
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

// DECISION: D214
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

const BASELINE: &str = ".agentrig/lint-baseline.yaml";

// DECISION: D235
#[test]
fn a_leftover_lint_baseline_needs_no_approval_and_accepts_no_error() {
    let (_temp, root) = installed();
    start(&root, "baseline");
    let accepting = "markdown-width:\n  README.md: 1\n";
    fs::write(root.join(BASELINE), accepting).unwrap();
    let added = committed(&root, "added");
    assert_eq!(added.code, Some(0), "{}", added.output());
    fs::write(root.join("README.md"), format!("{}\n", "x".repeat(130))).unwrap();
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
